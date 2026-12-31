//! The devices' requests: from the host's service to `LinkHost.serve` in `src/http.ts`, and the answers back.

use std::{
    convert::Infallible,
    pin::Pin,
    sync::{Arc, Mutex, PoisonError},
    task::{Context, Poll},
};

use async_channel::Sender;
use bytes::Bytes;
use http_body::{Body as _, Frame, SizeHint};
use nsh_core::prelude::*;
use tokio::{select, sync::oneshot};
use tokio_util::sync::CancellationToken;
use tower_service::Service;
use xshell_link_core::{
    Body, Host,
    http::{Request, Response, StatusCode, request::Parts},
};

use super::Device;
use crate::{
    exchange::{AppBody, Bodies, GivenUp, Header, header_list, header_map, no_body},
    failure::given_up,
    role::off_engine,
};

type Reply = oneshot::Sender<Response<AppBody>>;

/// A request that waits for the app.
pub(super) struct Asked {
    request: Request<Body>,
    reply: Reply,
    end: End,
}

/// How an exchange ended.
#[derive(Debug, Clone, Default)]
struct End {
    /// The answer has gone out whole.
    done: CancellationToken,
    /// The device gave it up or is gone.
    given_up: CancellationToken,
}

/// Held for as long as the device waits for the answer or reads it.
struct Waiting(End);

impl Drop for Waiting {
    fn drop(&mut self) {
        if !self.0.done.is_cancelled() {
            self.0.given_up.cancel();
        }
    }
}

/// The service that a host answers with: it hands each request to the app and waits.
#[derive(Debug, Clone)]
pub(super) struct Requests(pub(super) Sender<Asked>);

impl std::fmt::Debug for Asked {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Asked").finish_non_exhaustive()
    }
}

impl Service<Request<Body>> for Requests {
    type Response = Response<Answer>;
    type Error = Infallible;
    type Future = Pin<Box<dyn Future<Output = Result<Response<Answer>, Infallible>> + Send>>;

    fn poll_ready(&mut self, _: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, request: Request<Body>) -> Self::Future {
        let app = self.0.clone();
        let end = End::default();
        let waiting = Waiting(end.clone());
        Box::pin(async move {
            let (reply, answer) = oneshot::channel();
            let asked = Asked {
                request,
                reply,
                end,
            };
            let answer = if app.send(asked).await.is_err() {
                // The host is stopping.
                only(StatusCode::SERVICE_UNAVAILABLE)
            } else {
                // The app let go of the request without a word.
                answer
                    .await
                    .unwrap_or_else(|_| only(StatusCode::INTERNAL_SERVER_ERROR))
            };
            Ok(answer.map(|body| Answer { body, waiting }))
        })
    }
}

fn only(status: StatusCode) -> Response<AppBody> {
    let mut answer = Response::new(no_body());
    *answer.status_mut() = status;
    answer
}

/// An answer's body, which knows whether all of it was read.
pub(super) struct Answer {
    body: AppBody,
    waiting: Waiting,
}

impl http_body::Body for Answer {
    type Data = Bytes;
    type Error = GivenUp;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, GivenUp>>> {
        let frame = Pin::new(&mut self.body).poll_frame(cx);
        if matches!(frame, Poll::Ready(None)) {
            self.waiting.0.done.cancel();
        }
        frame
    }

    fn is_end_stream(&self) -> bool {
        let ended = self.body.is_end_stream();
        // Nobody asks it for more then.
        if ended {
            self.waiting.0.done.cancel();
        }
        ended
    }

    fn size_hint(&self) -> SizeHint {
        self.body.size_hint()
    }
}

/// An answer without its body.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct AnswerToSend {
    /// Such as 200.
    pub status: u16,
    /// Its headers.
    pub headers: Vec<Header>,
    /// Whether a body follows.
    pub has_body: bool,
}

/// A device's request, until the app has answered it.
#[class(interface)]
pub struct IncomingRequest {
    device: Device,
    head: Parts,
    has_body: bool,
    bodies: Arc<Bodies>,
    /// `None` once the app has answered.
    reply: Mutex<Option<Reply>>,
    end: End,
}

impl IncomingRequest {
    pub(super) fn new(
        host: &Host,
        Asked {
            request,
            reply,
            end,
        }: Asked,
    ) -> Self {
        let (mut head, body) = request.into_parts();
        let device = head
            .extensions
            .remove::<xshell_link_core::Device>()
            .expect("the core says which device asks");
        Self {
            device: Device::seen(host, device),
            has_body: !body.is_end_stream(),
            head,
            bodies: Arc::new(Bodies::new(None, Some(body))),
            reply: Mutex::new(Some(reply)),
            end,
        }
    }
}

#[class]
impl IncomingRequest {
    /// The device that sent it.
    #[getter]
    pub fn device(&self) -> Device {
        self.device.clone()
    }

    /// Such as `"GET"`.
    #[getter]
    pub fn method(&self) -> String {
        self.head.method.to_string()
    }

    /// The path, and the query if there is one.
    #[getter]
    pub fn path(&self) -> String {
        self.head.uri.to_string()
    }

    /// Its headers.
    #[getter]
    pub fn headers(&self) -> Vec<Header> {
        header_list(&self.head.headers)
    }

    /// Whether a body follows, for `read`.
    #[getter]
    pub fn has_body(&self) -> bool {
        self.has_body
    }

    /// Resolves with the next bytes of the request's body, or `null` at its end.
    pub async fn read(this: Instance<IncomingRequest>) -> Result<Option<Vec<u8>>, JsError> {
        let bodies = this.with(|request| Arc::clone(&request.bodies));
        off_engine(async move { bodies.read().await }).await
    }

    /// Answers it. The body follows by `send`. Call it once.
    pub fn answer(&self, answer: AnswerToSend) -> Result<(), JsError> {
        let mut response = only(
            StatusCode::from_u16(answer.status)
                .map_err(|error| JsError::Range(error.to_string()))?,
        );
        *response.headers_mut() = header_map(answer.headers)?;
        let reply = self
            .reply
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
            .ok_or_else(given_up)?;
        if answer.has_body {
            *response.body_mut() = self.bodies.begin();
        }
        // Fails when the device has gone, which `given_up` tells.
        let _ = reply.send(response);
        Ok(())
    }

    /// Sends more of the answer's body, and resolves once link has it; with `false` when the device wants no more.
    pub async fn send(this: Instance<IncomingRequest>, bytes: Vec<u8>) -> bool {
        let bodies = this.with(|request| Arc::clone(&request.bodies));
        off_engine(async move { bodies.send(bytes).await }).await
    }

    /// Ends the answer's body.
    pub async fn finish(this: Instance<IncomingRequest>) {
        let bodies = this.with(|request| Arc::clone(&request.bodies));
        off_engine(async move { bodies.finish().await }).await;
    }

    /// Waits until it is over. Resolves with `true` when the device gave it up or is gone, and with `false` when the answer
    /// has gone out whole.
    pub async fn given_up(this: Instance<IncomingRequest>) -> bool {
        let end = this.with(|request| request.end.clone());
        select! {
            biased;
            () = end.done.cancelled() => false,
            () = end.given_up.cancelled() => true,
        }
    }

    /// Breaks the answer off, for one that the app can't finish.
    pub fn close(&self) {
        self.bodies.close();
        self.reply
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
    }
}

/// When TSX lets go of it without answering.
impl Drop for IncomingRequest {
    fn drop(&mut self) {
        self.bodies.close();
    }
}
