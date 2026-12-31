//! A request and its answer as `src/index.ts` holds them, to make of them the `Request` and `Response` that apps see:
//! those are NSH's own, which only TypeScript can make.

use std::{convert::Infallible, sync::Arc};

use bytes::Bytes;
use http_body_util::{
    BodyExt, Empty,
    channel::{Channel, Sender},
    combinators::UnsyncBoxBody,
};
use link_core::{
    Body, Client,
    http::{HeaderMap, HeaderName, HeaderValue, Request},
    iroh::EndpointId,
};
use nsh_core::prelude::*;
use tokio::{select, sync::Mutex};
use tokio_util::sync::CancellationToken;

use super::{
    failure::{failed, given_up},
    off_engine,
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
struct GivenUp;

type Asked = Request<UnsyncBoxBody<Bytes, GivenUp>>;

/// A request on its way to a host, and the answer on its way back.
#[class(interface)]
pub struct Exchange {
    client: Arc<Client>,
    host: EndpointId,
    /// Until `answer` sends it.
    request: Arc<Mutex<Option<Asked>>>,
    bodies: Arc<Bodies>,
}

struct Bodies {
    /// What the app sends; `None` once it has all been sent.
    out: Arc<Mutex<Option<Sender<Bytes, GivenUp>>>>,
    /// What comes in; `None` before the head is there and after the end.
    coming: Arc<Mutex<Option<Body>>>,
    closed: CancellationToken,
}

impl Exchange {
    /// Fails when the head is none that HTTP allows.
    pub(super) fn new(
        client: Arc<Client>,
        host: EndpointId,
        head: RequestHead,
    ) -> Result<Self, JsError> {
        let (out, body) = if head.has_body {
            let (out, body) = Channel::new(1);
            (Some(out), body.boxed_unsync())
        } else {
            let nothing = Empty::new().map_err(|never: Infallible| match never {});
            (None, nothing.boxed_unsync())
        };
        let mut request = Request::builder()
            .method(&*head.method)
            .uri(head.path)
            .body(body)
            .map_err(|error| JsError::Type(error.to_string()))?;
        *request.headers_mut() = header_map(head.headers)?;
        Ok(Self {
            client,
            host,
            request: Arc::new(Mutex::new(Some(request))),
            bodies: Arc::new(Bodies {
                out: Arc::new(Mutex::new(out)),
                coming: Arc::default(),
                closed: CancellationToken::new(),
            }),
        })
    }
}

#[class]
impl Exchange {
    /// Sends the request, and resolves with the head of the answer. The body goes out meanwhile, by `send`. Call it once.
    pub async fn answer(this: Instance<Exchange>) -> Result<AnswerHead, JsError> {
        let (client, host, request, bodies) = this.with(|exchange| {
            let Exchange {
                client,
                host,
                request,
                bodies,
            } = exchange;
            (
                Arc::clone(client),
                *host,
                Arc::clone(request),
                Arc::clone(bodies),
            )
        });
        off_engine(async move {
            let Some(request) = request.lock().await.take() else {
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
        let out = this.with(|exchange| Arc::clone(&exchange.bodies.out));
        out.lock_owned().await.take();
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
    async fn send(&self, bytes: Vec<u8>) -> bool {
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

    async fn read(&self) -> Result<Option<Vec<u8>>, JsError> {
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

    fn close(&self) {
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

/// Leaves the body without an end. Dropping the sender alone would end it as if all had been sent.
fn give_up(out: &mut Option<Sender<Bytes, GivenUp>>) {
    if let Some(sender) = out.take() {
        sender.abort(GivenUp);
    }
}

fn header_map(headers: Vec<Header>) -> Result<HeaderMap, JsError> {
    let mut map = HeaderMap::with_capacity(headers.len());
    for Header { name, value } in headers {
        let wrong = |error: &dyn std::fmt::Display| JsError::Type(format!("{name}: {error}"));
        let key = HeaderName::try_from(&name).map_err(|error| wrong(&error))?;
        let value = HeaderValue::try_from(value).map_err(|error| wrong(&error))?;
        map.append(key, value);
    }
    Ok(map)
}

fn header_list(headers: &HeaderMap) -> Vec<Header> {
    headers
        .iter()
        .map(|(name, value)| Header {
            name: name.to_string(),
            value: String::from_utf8_lossy(value.as_bytes()).into_owned(),
        })
        .collect()
}
