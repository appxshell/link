//! What can happen to a stream that a client opens to a host.

use std::error::Error;

use iroh::{
    EndpointId,
    endpoint::{ConnectionError, ReadError, WriteError},
};

use crate::connection::means_not_paired;

/// Why a stream couldn't be opened, or has broken off. iroh's own errors on the stream turn into it, with
/// `StreamError::from`.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum StreamError {
    /// This device hasn't joined a host with this identity.
    #[error("no joined host has the identity {0}")]
    UnknownHost(EndpointId),
    /// No connection could be made in time.
    #[error("the host can't be reached: {0}")]
    Unreachable(#[source] Box<dyn Error + Send + Sync>),
    /// The host doesn't trust this device any more. It has to pair again.
    #[error("the host doesn't trust this device any more")]
    NotPaired,
    /// The host gave the stream up, or the connection was lost.
    #[error("the stream broke off: {0}")]
    Interrupted(#[source] Box<dyn Error + Send + Sync>),
}

impl From<ConnectionError> for StreamError {
    fn from(error: ConnectionError) -> Self {
        if means_not_paired(&error) {
            Self::NotPaired
        } else {
            Self::Interrupted(error.into())
        }
    }
}

impl From<ReadError> for StreamError {
    fn from(error: ReadError) -> Self {
        match error {
            ReadError::ConnectionLost(error) => error.into(),
            error => Self::Interrupted(error.into()),
        }
    }
}

impl From<WriteError> for StreamError {
    fn from(error: WriteError) -> Self {
        match error {
            WriteError::ConnectionLost(error) => error.into(),
            error => Self::Interrupted(error.into()),
        }
    }
}
