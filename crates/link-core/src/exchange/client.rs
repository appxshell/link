//! The client's side of an exchange.

use std::{
    io,
    pin::Pin,
    task::{Context, Poll},
};

use bytes::Buf;
use http::{HeaderValue, Request, Response, Uri, header::HOST, uri::PathAndQuery};
use hyper::client::conn::http1;
use hyper_util::rt::TokioIo;
use iroh::endpoint::{Connection, SendStream, WriteError};
use tokio::{
    io::{AsyncWrite, join},
    select,
};
use tokio_util::sync::CancellationToken;
use tracing::debug;

use super::{
    BoxError,
    body::{Body, broken},
};
use crate::connection::StreamError;

/// Sends `request` on a stream of its own, and returns the answer once its head is there.
pub(crate) async fn send<B>(
    connection: Connection,
    mut request: Request<B>,
) -> Result<Response<Body>, StreamError>
where
    B: http_body::Body + Send + 'static,
    B::Data: Buf + Send,
    B::Error: Into<BoxError>,
{
    address(&connection, &mut request);
    let (sending, receiving) = connection.open_bi().await?;
    let io = TokioIo::new(join(receiving, Upload(sending)));
    let (mut sender, driver) = http1::handshake(io)
        .await
        .map_err(|error| broken(&connection, error))?;
    let given_up = CancellationToken::new();
    // Dropped with this future too, when nobody waits for the answer any more.
    let exchange = given_up.clone().drop_guard();
    tokio::spawn(async move {
        select! {
            ended = driver => if let Err(error) = ended {
                debug!(%error, "a request broke off");
            },
            // The driver itself would see it only with the next bytes, which may never come.
            () = given_up.cancelled() => {}
        }
    });
    let answer = sender
        .send_request(request)
        .await
        .map_err(|error| broken(&connection, error))?;
    Ok(answer.map(|incoming| Body::new(incoming, connection, Some(exchange))))
}

/// Leaves of the address what the host needs, and names the host as HTTP wants it.
fn address<B>(connection: &Connection, request: &mut Request<B>) {
    let path = request.uri().path_and_query().cloned();
    *request.uri_mut() = Uri::from(path.unwrap_or_else(|| PathAndQuery::from_static("/")));
    *request.version_mut() = http::Version::HTTP_11;
    let host = HeaderValue::from_str(&connection.remote_id().to_string());
    request
        .headers_mut()
        .insert(HOST, host.expect("an identity is hexadecimal"));
}

/// The stream a request goes out on. A host may answer without reading the request to its end; the rest then goes
/// nowhere, so that the answer is still read.
struct Upload(SendStream);

impl AsyncWrite for Upload {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.0)
            .poll_write(cx, bytes)
            .map(|written| match written {
                Err(WriteError::Stopped(_)) => Ok(bytes.len()),
                written => Ok(written?),
            })
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        AsyncWrite::poll_flush(Pin::new(&mut self.0), cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        AsyncWrite::poll_shutdown(Pin::new(&mut self.0), cx)
    }
}
