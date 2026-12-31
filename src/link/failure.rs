//! link-core's errors as TSX gets them: an `Error` with a `code` to branch on. `docs/reference/link.md` lists the codes.

use link_core::{
    FindError, ForgetError, InvalidCode, InvalidLink, PairError, RequestError, StreamError,
};
use nsh_core::prelude::JsError;

/// Why something failed, as a code.
pub(super) trait Coded: std::fmt::Display {
    /// The code. These enums can gain variants, which then go by `ERR_LINK_FAILED` until they are listed here.
    fn code(&self) -> &'static str;
}

impl Coded for InvalidLink {
    fn code(&self) -> &'static str {
        "ERR_LINK_INVALID_LINK"
    }
}

impl Coded for InvalidCode {
    fn code(&self) -> &'static str {
        "ERR_LINK_INVALID_CODE"
    }
}

impl Coded for FindError {
    fn code(&self) -> &'static str {
        match self {
            Self::NoDiscovery => "ERR_LINK_NO_DISCOVERY",
            Self::DiscoveryUnreachable(_) => "ERR_LINK_DISCOVERY_UNREACHABLE",
            Self::NotFound => "ERR_LINK_CODE_NOT_FOUND",
            Self::Wrong => "ERR_LINK_WRONG_CODE",
            Self::Void => "ERR_LINK_CODE_VOID",
            Self::Used => "ERR_LINK_USED",
            Self::Expired => "ERR_LINK_EXPIRED",
            Self::Unreachable(_) => "ERR_LINK_UNREACHABLE",
            Self::NotUnderstood => "ERR_LINK_NOT_UNDERSTOOD",
            _ => "ERR_LINK_FAILED",
        }
    }
}

impl Coded for PairError {
    fn code(&self) -> &'static str {
        match self {
            Self::Used => "ERR_LINK_USED",
            Self::Expired => "ERR_LINK_EXPIRED",
            Self::Unknown => "ERR_LINK_UNKNOWN_INVITATION",
            Self::Unreachable(_) => "ERR_LINK_UNREACHABLE",
            Self::HostFailed => "ERR_LINK_HOST_FAILED",
            Self::NotUnderstood => "ERR_LINK_NOT_UNDERSTOOD",
            Self::NotSaved(_) => "ERR_LINK_NOT_SAVED",
            _ => "ERR_LINK_FAILED",
        }
    }
}

impl Coded for RequestError {
    fn code(&self) -> &'static str {
        match self {
            Self::UnknownHost(_) => "ERR_LINK_UNKNOWN_HOST",
            Self::Unreachable(_) => "ERR_LINK_UNREACHABLE",
            Self::NotPaired => "ERR_LINK_NOT_PAIRED",
            Self::Interrupted(_) => "ERR_LINK_INTERRUPTED",
            Self::AnswerTooLong => "ERR_LINK_ANSWER_TOO_LONG",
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

impl Coded for ForgetError {
    fn code(&self) -> &'static str {
        match self {
            Self::UnknownHost(_) => "ERR_LINK_UNKNOWN_HOST",
            Self::NotSaved(_) => "ERR_LINK_NOT_SAVED",
            _ => "ERR_LINK_FAILED",
        }
    }
}

pub(super) fn failed<E: Coded>(error: E) -> JsError {
    JsError::Error(error.to_string()).with_code(error.code())
}

/// `why` is a sentence for the person.
pub(super) fn start_failed(why: impl ToString) -> JsError {
    JsError::Error(why.to_string()).with_code("ERR_LINK_START")
}

pub(super) fn not_started() -> JsError {
    JsError::Error("Link.start hasn't resolved yet".to_owned()).with_code("ERR_LINK_NOT_STARTED")
}

/// For bytes that come after the app has ended its side.
pub(super) fn stream_ended() -> JsError {
    JsError::Error("this side of the stream has ended".to_owned()).with_code("ERR_LINK_ENDED")
}

/// For an identity that can't be one, as for one that no joined host has.
pub(super) fn unknown_host(host: &str) -> JsError {
    JsError::Error(format!("no joined host has the identity {host:?}"))
        .with_code("ERR_LINK_UNKNOWN_HOST")
}

/// For a found host that the app has let go of.
pub(super) fn left() -> JsError {
    JsError::Error("the app has left this host".to_owned()).with_code("ERR_LINK_ENDED")
}
