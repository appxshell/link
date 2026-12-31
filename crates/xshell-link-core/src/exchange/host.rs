//! The host's side: whose requests come in, and the service that answers them.

use std::{
    convert::Infallible,
    fmt,
    future::poll_fn,
    pin::Pin,
    sync::{Arc, PoisonError, RwLock},
};

use bytes::Bytes;
use http::{Request, Response, StatusCode};
use http_body_util::{BodyExt, combinators::UnsyncBoxBody};
use hyper::{body::Incoming, server::conn::http1, service::service_fn};
use hyper_util::rt::TokioIo;
use iroh::endpoint::{Connection, RecvStream, SendStream};
use tokio::{io::join, select, task::JoinSet};
use tower_service::Service;
use tracing::{debug, warn};

use super::{BoxError, body::Body};
use crate::{connection::NOT_PAIRED, roster::Device};

type Answer = Response<UnsyncBoxBody<Bytes, BoxError>>;
type Answering = Pin<Box<dyn Future<Output = Answer> + Send>>;
type Answerer = Arc<dyn Fn(Request<Body>) -> Answering + Send + Sync>;

/// The app's service, once it has given one.
#[derive(Default)]
pub(crate) struct Services(RwLock<Option<Answerer>>);

impl Services {
    /// Answers every request from now on with `service`.
    pub(crate) fn set<S, B>(&self, service: S)
    where
        S: Service<Request<Body>, Response = Response<B>> + Clone + Send + Sync + 'static,
        S::Error: Into<BoxError>,
        S::Future: Send,
        B: http_body::Body<Data = Bytes> + Send + 'static,
        B::Error: Into<BoxError>,
    {
        let answerer: Answerer = Arc::new(move |request| {
            let mut service = service.clone();
            Box::pin(async move {
                let answer = async {
                    poll_fn(|cx| service.poll_ready(cx)).await?;
                    service.call(request).await
                };
                match answer.await {
                    Ok(answer) => answer.map(|body| body.map_err(Into::into).boxed_unsync()),
                    Err(error) => {
                        let error: BoxError = error.into();
                        warn!(%error, "the app's service failed to answer a request");
                        status(StatusCode::INTERNAL_SERVER_ERROR)
                    }
                }
            })
        });
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = Some(answerer);
    }

    fn current(&self) -> Option<Answerer> {
        self.0
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Answers the requests on a device's connection until it ends, and lets go of those still being answered then.
    /// `device` gives what the roster has of it, for each request anew.
    pub(crate) async fn answer(
        &self,
        connection: &Connection,
        device: impl Fn() -> Option<Device>,
    ) {
        let mut answering = JoinSet::new();
        loop {
            select! {
                stream = connection.accept_bi() => {
                    let Ok(stream) = stream else { return };
                    let Some(device) = device() else {
                        // Revoked just now.
                        connection.close(NOT_PAIRED, b"not paired");
                        return;
                    };
                    answering.spawn(answer(stream, connection.clone(), device, self.current()));
                }
                // Lets go of those that are done.
                Some(_) = answering.join_next() => {}
            }
        }
    }
}

impl fmt::Debug for Services {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Services").finish_non_exhaustive()
    }
}

async fn answer(
    (send, receive): (SendStream, RecvStream),
    connection: Connection,
    device: Device,
    answerer: Option<Answerer>,
) {
    let service = service_fn(|request: Request<Incoming>| {
        let mut request = request.map(|incoming| Body::new(incoming, connection.clone(), None));
        request.extensions_mut().insert(device.clone());
        let answering = answerer.as_ref().map(|answerer| answerer(request));
        async {
            Ok::<_, Infallible>(match answering {
                Some(answering) => answering.await,
                None => status(StatusCode::SERVICE_UNAVAILABLE),
            })
        }
    });
    let served = http1::Builder::new()
        .keep_alive(false)
        .serve_connection(TokioIo::new(join(receive, send)), service);
    if let Err(error) = served.await {
        debug!(id = %device.id, %error, "a device's request broke off");
    }
}

/// An answer that is only a status.
fn status(status: StatusCode) -> Answer {
    let nothing = http_body_util::Empty::new().map_err(|never: Infallible| match never {});
    let mut answer = Response::new(nothing.boxed_unsync());
    *answer.status_mut() = status;
    answer
}
