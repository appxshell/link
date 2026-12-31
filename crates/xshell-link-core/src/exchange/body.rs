//! What a request or an answer carries, as it arrives.

use std::{
    pin::Pin,
    task::{Context, Poll},
};

use bytes::Bytes;
use http_body::{Frame, SizeHint};
use http_body_util::BodyExt;
use hyper::body::Incoming;
use iroh::endpoint::Connection;
use tokio_util::sync::DropGuard;

use crate::connection::StreamError;

/// The body of an answer to a client, or of a request to a host, read as it arrives. Dropping it tells the other side
/// that the rest isn't wanted.
///
/// It is an [`http_body::Body`], so what takes one, such as axum, takes this.
#[derive(Debug)]
pub struct Body {
    incoming: Incoming,
    /// Knows why, when the body breaks off.
    connection: Connection,
    /// On the client, gives up the stream.
    _exchange: Option<DropGuard>,
}

impl Body {
    pub(super) fn new(
        incoming: Incoming,
        connection: Connection,
        exchange: Option<DropGuard>,
    ) -> Self {
        Self {
            incoming,
            connection,
            _exchange: exchange,
        }
    }

    /// Waits for the next bytes; `None` at the end. Where one piece ends and the next begins says nothing about how they
    /// were sent.
    pub async fn chunk(&mut self) -> Result<Option<Bytes>, StreamError> {
        while let Some(frame) = self.frame().await {
            // Trailers are the other kind.
            if let Ok(bytes) = frame?.into_data() {
                return Ok(Some(bytes));
            }
        }
        Ok(None)
    }

    /// The whole body, however long: it is held in memory. Read one that may be too long with [`chunk`](Self::chunk).
    pub async fn bytes(self) -> Result<Bytes, StreamError> {
        Ok(self.collect().await?.to_bytes())
    }
}

impl http_body::Body for Body {
    type Data = Bytes;
    type Error = StreamError;

    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, StreamError>>> {
        let this = self.get_mut();
        Pin::new(&mut this.incoming)
            .poll_frame(cx)
            .map_err(|error| broken(&this.connection, error))
    }

    fn is_end_stream(&self) -> bool {
        self.incoming.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        self.incoming.size_hint()
    }
}

/// Why an exchange on `connection` broke off. hyper tells only that it did.
pub(super) fn broken(connection: &Connection, error: hyper::Error) -> StreamError {
    match connection.close_reason() {
        Some(reason) => reason.into(),
        None => StreamError::Interrupted(error.into()),
    }
}
