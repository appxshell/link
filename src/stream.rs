//! A two-way stream as TSX holds it. A client opens it and a host accepts it; here its two sides wait for each other's
//! turn and end together.

use std::sync::Arc;

use nsh_core::prelude::*;
use tokio::{select, sync::Mutex};
use tokio_util::sync::CancellationToken;
use xshell_link_core::{
    StreamError,
    iroh::endpoint::{RecvStream, SendStream, VarInt},
};

use crate::{
    failure::{failed, stream_ended},
    role::off_engine,
};

/// The most that one `read` brings, in bytes.
const MOST: usize = 64 * 1024;

/// What the other side sees when the app closes a stream.
const CLOSED: VarInt = VarInt::from_u32(0);

/// A stream between a device and its host, open for as long as both sides want it: bytes there and bytes back, each in the order they were
/// sent.
#[class(interface)]
pub struct LinkStream(Arc<Sides>);

struct Sides {
    /// `None` once this side has ended.
    send: Arc<Mutex<Option<SendStream>>>,
    /// `None` once the other side has ended.
    receive: Arc<Mutex<Option<RecvStream>>>,
    closed: CancellationToken,
}

impl LinkStream {
    pub(crate) fn new((send, receive): (SendStream, RecvStream)) -> Self {
        Self(Arc::new(Sides {
            send: Arc::new(Mutex::new(Some(send))),
            receive: Arc::new(Mutex::new(Some(receive))),
            closed: CancellationToken::new(),
        }))
    }
}

#[class]
impl LinkStream {
    /// Sends bytes, after those of the calls before. Resolves once link has them, which waits while the other side reads
    /// more slowly than the app sends.
    pub async fn send(this: Instance<LinkStream>, bytes: Vec<u8>) -> Result<(), JsError> {
        let sides = this.with(|stream| Arc::clone(&stream.0));
        // Asked for here, on the one thread that TSX runs on, so that calls keep their order.
        let mut send = Arc::clone(&sides.send).lock_owned().await;
        off_engine(async move {
            let Some(stream) = &mut *send else {
                return Err(stream_ended());
            };
            select! {
                biased;
                () = sides.closed.cancelled() => {}
                sent = stream.write_all(&bytes) => {
                    return sent.map_err(|error| failed(StreamError::from(error)));
                }
            }
            give_up(&mut send);
            Err(stream_ended())
        })
        .await
    }

    /// Waits for bytes and resolves with them, at most 64 KiB; `null` once the other side has ended, or after `close`.
    /// Where one call's bytes end and the next one's begin says nothing about how they were sent.
    pub async fn read(this: Instance<LinkStream>) -> Result<Option<Vec<u8>>, JsError> {
        let sides = this.with(|stream| Arc::clone(&stream.0));
        let mut receive = Arc::clone(&sides.receive).lock_owned().await;
        off_engine(async move {
            let Some(stream) = &mut *receive else {
                return Ok(None);
            };
            let read = select! {
                biased;
                () = sides.closed.cancelled() => None,
                read = stream.read_chunk(MOST) => {
                    read.map_err(|error| failed(StreamError::from(error)))?
                }
            };
            if read.is_none() {
                stop(&mut receive);
            }
            Ok(read.map(Vec::from))
        })
        .await
    }

    /// Says that nothing more comes, after the bytes of every `send` before. What the other side still sends can be read.
    pub async fn finish(this: Instance<LinkStream>) {
        let send = this.with(|stream| Arc::clone(&stream.0.send));
        if let Some(mut stream) = send.lock_owned().await.take() {
            // Fails only for a stream that has broken off, and reading says so.
            let _ = stream.finish();
        }
    }

    /// Ends both sides at once, for a stream that isn't wanted any more. Bytes on their way may be lost, a waiting `read`
    /// resolves with `null`, and the other side sees that the stream was given up.
    pub fn close(&self) {
        self.0.close();
    }
}

impl Sides {
    fn close(&self) {
        self.closed.cancel();
        // A side that is busy sees it and does the same.
        if let Ok(mut send) = self.send.try_lock() {
            give_up(&mut send);
        }
        if let Ok(mut receive) = self.receive.try_lock() {
            stop(&mut receive);
        }
    }
}

/// When TSX lets go of the stream without closing it.
impl Drop for LinkStream {
    fn drop(&mut self) {
        self.0.close();
    }
}

fn give_up(send: &mut Option<SendStream>) {
    if let Some(mut stream) = send.take() {
        // Fails only when it has ended already.
        let _ = stream.reset(CLOSED);
    }
}

fn stop(receive: &mut Option<RecvStream>) {
    if let Some(mut stream) = receive.take() {
        // The same.
        let _ = stream.stop(CLOSED);
    }
}
