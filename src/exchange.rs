//! A request and its answer as `src/http.ts` holds them, to make of them the `Request` and `Response` that apps see:
//! those are NSH's own, which only TypeScript can make. Here are a client's; a host's are in `link_host`.

use std::{convert::Infallible, sync::Arc};

use bytes::Bytes;
use http_body_util::{
    BodyExt, Empty,
    channel::{Channel, Sender},
    combinators::UnsyncBoxBody,
};
use nsh_core::prelude::*;
use tokio::{select, sync::Mutex};
use tokio_util::sync::CancellationToken;
use xshell_link_core::{
    Body, Client,
    http::{HeaderMap, HeaderName, HeaderValue, Request},
    iroh::EndpointId,
};

use crate::{
    failure::{failed, given_up},
    role::off_engine,
};

/// One header; a name can come more than once.
#[derive(Debug, Clone, PartialEq, JsObject)]
#[prop(rename = "LinkHeader")]
pub struct Header {
    /// Its name.
    pub name: String,
    /// Its value.
    pub value: String,
}

/// A request without its body.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct RequestHead {
    /// Such as `"GET"`.
    pub method: String,
    /// The path, and the query if there is one.
    pub path: String,
    /// Its headers.
    pub headers: Vec<Header>,
    /// Whether a body follows.
    pub has_body: bool,
}

/// An answer without its body.
#[derive(Debug, Clone, PartialEq, JsObject)]
pub struct AnswerHead {
    /// Such as 200.
    pub status: u16,
    /// Its headers.
    pub headers: Vec<Header>,
}

/// Why a body that an app sends has no end.
#[derive(Debug, thiserror::Error)]
#[error("the app gave it up")]
pub(crate) struct GivenUp;

/// A body that an app sends.
pub(crate) type AppBody = UnsyncBoxBody<Bytes, GivenUp>;

/// A request that hasn't gone out yet, and whom it is for.
struct Unsent {
    client: Arc<Client>,
    host: EndpointId,
    request: Request<AppBody>,
}

/// A request on its way to a host, and the answer on its way back.
#[class(interface)]
pub struct Exchange {
    /// Until `answer` sends it.
    request: Arc<Mutex<Option<Unsent>>>,
    bodies: Arc<Bodies>,
}

/// The two bodies of an exchange, on either side: what the app sends, and what comes in.
pub(crate) struct Bodies {
    /// `None` before the app sends one and once it has all been sent.
    out: Arc<Mutex<Option<Sender<Bytes, GivenUp>>>>,
    /// `None` before the head is there and after the end.
    coming: Arc<Mutex<Option<Body>>>,
    closed: CancellationToken,
}

impl Exchange {
    /// Fails when the head is none that HTTP allows.
    pub(crate) fn new(
        client: Arc<Client>,
        host: EndpointId,
        head: RequestHead,
    ) -> Result<Self, JsError> {
        let bodies = Bodies::new(None, None);
        let body = if head.has_body {
            bodies.begin()
        } else {
            no_body()
        };
        let mut request = Request::builder()
            .method(&*head.method)
            .uri(head.path)
            .body(body)
            .map_err(|error| JsError::Type(error.to_string()))?;
        *request.headers_mut() = header_map(head.headers)?;
        Ok(Self {
            request: Arc::new(Mutex::new(Some(Unsent {
                client,
                host,
                request,
            }))),
            bodies: Arc::new(bodies),
        })
    }
}

#[class]
impl Exchange {
    /// Sends the request, and resolves with the head of the answer. The body goes out meanwhile, by `send`. Call it once.
    pub async fn answer(this: Instance<Exchange>) -> Result<AnswerHead, JsError> {
        let (request, bodies) =
            this.with(|exchange| (Arc::clone(&exchange.request), Arc::clone(&exchange.bodies)));
        off_engine(async move {
            let Some(Unsent {
                client,
                host,
                request,
            }) = request.lock().await.take()
            else {
                return Err(given_up());
            };
            let answer = select! {
                biased;
                () = bodies.closed.cancelled() => return Err(given_up()),
                answer = client.fetch(host, request) => answer.map_err(failed)?,
            };
            let (head, body) = answer.into_parts();
            *bodies.coming.lock().await = Some(body);
            // Closed in between, nobody else lets go of it.
            if bodies.closed.is_cancelled() {
                bodies.close();
                return Err(given_up());
            }
            Ok(AnswerHead {
                status: head.status.as_u16(),
                headers: header_list(&head.headers),
            })
        })
        .await
    }

    /// Sends more of the request's body, and resolves once link has it; with `false` when the host wants no more.
    pub async fn send(this: Instance<Exchange>, bytes: Vec<u8>) -> bool {
        let bodies = this.with(|exchange| Arc::clone(&exchange.bodies));
        off_engine(async move { bodies.send(bytes).await }).await
    }

    /// Ends the request's body.
    pub async fn finish(this: Instance<Exchange>) {
        let bodies = this.with(|exchange| Arc::clone(&exchange.bodies));
        bodies.finish().await;
    }

    /// Resolves with the next bytes of the answer's body, or `null` at its end.
    pub async fn read(this: Instance<Exchange>) -> Result<Option<Vec<u8>>, JsError> {
        let bodies = this.with(|exchange| Arc::clone(&exchange.bodies));
        off_engine(async move { bodies.read().await }).await
    }

    /// Gives up what hasn't been sent or read.
    pub fn close(&self) {
        self.bodies.close();
    }
}

impl Bodies {
    pub(crate) fn new(out: Option<Sender<Bytes, GivenUp>>, coming: Option<Body>) -> Self {
        Self {
            out: Arc::new(Mutex::new(out)),
            coming: Arc::new(Mutex::new(coming)),
            closed: CancellationToken::new(),
        }
    }

    /// The body that the app is about to send.
    pub(crate) fn begin(&self) -> AppBody {
        let (sender, body) = Channel::new(1);
        // Nobody else holds it before there is something to send.
        if let Ok(mut out) = self.out.try_lock() {
            *out = Some(sender);
        }
        body.boxed_unsync()
    }

    pub(crate) async fn send(&self, bytes: Vec<u8>) -> bool {
        let mut out = self.out.lock().await;
        let Some(sender) = &mut *out else {
            return false;
        };
        let sent = select! {
            biased;
            () = self.closed.cancelled() => {
                give_up(&mut out);
                return false;
            }
            sent = sender.send_data(bytes.into()) => sent.is_ok(),
        };
        if !sent {
            out.take();
        }
        sent
    }

    pub(crate) async fn finish(&self) {
        self.out.lock().await.take();
    }

    pub(crate) async fn read(&self) -> Result<Option<Vec<u8>>, JsError> {
        let mut coming = self.coming.lock().await;
        let read = match &mut *coming {
            // Not a clean end: more may have been on its way.
            _ if self.closed.is_cancelled() => Err(given_up()),
            None => return Ok(None),
            Some(body) => select! {
                biased;
                () = self.closed.cancelled() => Err(given_up()),
                read = body.chunk() => read.map_err(failed),
            },
        };
        if !matches!(read, Ok(Some(_))) {
            coming.take();
        }
        Ok(read?.map(Vec::from))
    }

    pub(crate) fn close(&self) {
        self.closed.cancel();
        // A side that is busy sees it and does the same.
        if let Ok(mut out) = self.out.try_lock() {
            give_up(&mut out);
        }
        if let Ok(mut coming) = self.coming.try_lock() {
            coming.take();
        }
    }
}

/// When TSX lets go of the answer without reading it to the end.
impl Drop for Exchange {
    fn drop(&mut self) {
        self.bodies.close();
    }
}

/// A body with nothing in it.
pub(crate) fn no_body() -> AppBody {
    Empty::new()
        .map_err(|never: Infallible| match never {})
        .boxed_unsync()
}

/// Leaves the body without an end. Dropping the sender alone would end it as if all had been sent.
fn give_up(out: &mut Option<Sender<Bytes, GivenUp>>) {
    if let Some(sender) = out.take() {
        sender.abort(GivenUp);
    }
}

pub(crate) fn header_map(headers: Vec<Header>) -> Result<HeaderMap, JsError> {
    let mut map = HeaderMap::with_capacity(headers.len());
    for Header { name, value } in headers {
        let wrong = |error: &dyn std::fmt::Display| JsError::Type(format!("{name}: {error}"));
        let key = HeaderName::try_from(&name).map_err(|error| wrong(&error))?;
        let value = HeaderValue::try_from(value).map_err(|error| wrong(&error))?;
        map.append(key, value);
    }
    Ok(map)
}

pub(crate) fn header_list(headers: &HeaderMap) -> Vec<Header> {
    headers
        .iter()
        .map(|(name, value)| Header {
            name: name.to_string(),
            value: String::from_utf8_lossy(value.as_bytes()).into_owned(),
        })
        .collect()
}
