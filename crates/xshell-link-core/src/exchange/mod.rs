//! Requests and answers as HTTP/1.1, one of each on every stream of [`ALPN`]. link moves them; the app answers in its own
//! process.

mod body;
mod client;
mod host;

pub use self::body::Body;
pub(crate) use self::{client::send, host::Services};

/// The protocol of a connection whose streams each carry one request and its answer.
pub(crate) const ALPN: &[u8] = b"xshell/link/http/1";

type BoxError = Box<dyn std::error::Error + Send + Sync>;
