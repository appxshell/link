//! The core's errors as TSX gets them: an `Error` with a `code` to branch on. `docs/reference/link.md` lists the codes.

use nsh_core::prelude::JsError;
use xshell_link_core::{ChangeError, ForgetError, ManageError, PairError, StreamError};

/// Why something failed, as a code.
pub(crate) trait Coded: std::fmt::Display {
    /// The code. These enums can gain variants, which then go by `ERR_LINK_FAILED` until they are listed here.
    fn code(&self) -> &'static str;
}

impl Coded for PairError {
    fn code(&self) -> &'static str {
        match self {
            Self::InvalidCode => "ERR_LINK_INVALID_CODE",
            Self::Used => "ERR_LINK_USED",
            Self::Expired => "ERR_LINK_EXPIRED",
            Self::Unknown => "ERR_LINK_UNKNOWN_CODE",
            Self::Unreachable(_) => "ERR_LINK_UNREACHABLE",
            Self::HostFailed => "ERR_LINK_HOST_FAILED",
            Self::NotUnderstood => "ERR_LINK_NOT_UNDERSTOOD",
            Self::NotSaved(_) => "ERR_LINK_NOT_SAVED",
            _ => "ERR_LINK_FAILED",
        }
    }
}

impl Coded for StreamError {
    fn code(&self) -> &'static str {
        match self {
            Self::UnknownHost(_) => "ERR_LINK_UNKNOWN_HOST",
            Self::Unreachable(_) => "ERR_LINK_UNREACHABLE",
            Self::NotPaired => "ERR_LINK_NOT_PAIRED",
            Self::Interrupted(_) => "ERR_LINK_INTERRUPTED",
            _ => "ERR_LINK_FAILED",
        }
    }
}

impl Coded for ChangeError {
    fn code(&self) -> &'static str {
        match self {
            Self::UnknownDevice(_) => "ERR_LINK_UNKNOWN_DEVICE",
            Self::InvalidName => "ERR_LINK_INVALID_NAME",
            Self::NotSaved(_) => "ERR_LINK_NOT_SAVED",
            _ => "ERR_LINK_FAILED",
        }
    }
}

impl Coded for ManageError {
    fn code(&self) -> &'static str {
        match self {
            Self::NoAnswer(error) => error.code(),
            Self::NotAllowed => "ERR_LINK_NOT_ALLOWED",
            Self::UnknownDevice => "ERR_LINK_UNKNOWN_DEVICE",
            Self::InvalidName => "ERR_LINK_INVALID_NAME",
            Self::HostFailed => "ERR_LINK_HOST_FAILED",
            Self::NotUnderstood => "ERR_LINK_NOT_UNDERSTOOD",
            _ => "ERR_LINK_FAILED",
        }
    }
}

impl Coded for ForgetError {
    fn code(&self) -> &'static str {
        match self {
            Self::UnknownHost(_) => "ERR_LINK_UNKNOWN_HOST",
            Self::NotSaved(_) => "ERR_LINK_NOT_SAVED",
            _ => "ERR_LINK_FAILED",
        }
    }
}

pub(crate) fn failed<E: Coded>(error: E) -> JsError {
    JsError::Error(error.to_string()).with_code(error.code())
}

/// `why` is a sentence for the person.
pub(crate) fn start_failed(why: impl ToString) -> JsError {
    JsError::Error(why.to_string()).with_code("ERR_LINK_START")
}

/// `role` is `Link` or `LinkHost`.
pub(crate) fn not_started(role: &str) -> JsError {
    JsError::Error(format!(
        "{role}.start hasn't resolved yet, or it was stopped"
    ))
    .with_code("ERR_LINK_NOT_STARTED")
}

/// For bytes that come after the app has ended its side.
pub(crate) fn stream_ended() -> JsError {
    JsError::Error("this side of the stream has ended".to_owned()).with_code("ERR_LINK_ENDED")
}

/// For an identity that can't be one, as for one that no joined host has.
pub(crate) fn unknown_host(host: &str) -> JsError {
    JsError::Error(format!("no joined host has the identity {host:?}"))
        .with_code("ERR_LINK_UNKNOWN_HOST")
}

/// For an identity that can't be one, as for one that isn't on the roster.
pub(crate) fn unknown_device(device: &str) -> JsError {
    JsError::Error(format!(
        "no device on the roster has the identity {device:?}"
    ))
    .with_code("ERR_LINK_UNKNOWN_DEVICE")
}

/// For a request that the app has given up.
pub(crate) fn given_up() -> JsError {
    JsError::Error("the app gave the request up".to_owned()).with_code("ERR_LINK_ENDED")
}
