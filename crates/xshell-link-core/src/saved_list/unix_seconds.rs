//! How a saved list holds a time: whole seconds since 1970, or `null`.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Deserializer, Serializer, de::Error};

/// The time as the file keeps it, so that an entry reads the same before and after a restart.
pub(crate) fn now() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(since_1970(SystemTime::now()))
}

fn since_1970(time: SystemTime) -> u64 {
    // A clock before 1970 is a clock that isn't set.
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

pub(crate) fn serialize<S: Serializer>(time: &SystemTime, to: S) -> Result<S::Ok, S::Error> {
    to.serialize_u64(since_1970(*time))
}

pub(crate) fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<SystemTime, D::Error> {
    time(u64::deserialize(from)?)
}

fn time<E: Error>(seconds: u64) -> Result<SystemTime, E> {
    UNIX_EPOCH
        .checked_add(Duration::from_secs(seconds))
        .ok_or_else(|| E::custom("a time this system can't hold"))
}

/// The same for a time that may be missing.
pub(crate) mod option {
    use super::{Deserialize, Deserializer, Serializer, SystemTime};

    pub(crate) fn serialize<S: Serializer>(
        time: &Option<SystemTime>,
        to: S,
    ) -> Result<S::Ok, S::Error> {
        match time {
            Some(time) => super::serialize(time, to),
            None => to.serialize_none(),
        }
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        from: D,
    ) -> Result<Option<SystemTime>, D::Error> {
        Option::<u64>::deserialize(from)?
            .map(super::time)
            .transpose()
    }
}
