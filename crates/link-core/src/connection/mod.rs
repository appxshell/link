//! The iroh endpoint, which only this module makes, the codes link closes connections with, and the path a connection
//! takes.

use std::time::Duration;

use iroh::{
    Endpoint, RelayMode, SecretKey,
    endpoint::{BindError, Connection, ConnectionError, VarInt, presets},
};

/// What a host closes a connection with when the device isn't on its roster, or has just been taken off it.
///
/// Codes from `0x6c696e00` to `0x6c696eff` are link's. An app closes its connections with others.
pub const NOT_PAIRED: VarInt = VarInt::from_u32(0x6c69_6e01);

/// Closes a connection that has done its work.
pub(crate) const DONE: VarInt = VarInt::from_u32(0);

/// The start of every ALPN that is link's own.
pub(crate) const RESERVED_ALPNS: &[u8] = b"xshell/link/";

/// Opens the endpoint of one role. It uses the relays given and no discovery service, so it can be reached only by who
/// has its address.
pub(crate) async fn open_endpoint(
    key: SecretKey,
    relays: RelayMode,
    alpns: Vec<Vec<u8>>,
) -> Result<Endpoint, BindError> {
    Endpoint::builder(presets::Minimal)
        .secret_key(key)
        .relay_mode(relays)
        .alpns(alpns)
        .bind()
        .await
}

/// The way a connection's data travels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Path {
    /// From one device to the other.
    Direct,
    /// Through a relay, which sees which devices talk and when, but not what they say.
    Relayed,
}

/// The path a connection uses now and its round trip; `None` while it is between two.
pub(crate) fn path_now(connection: &Connection) -> Option<(Path, Duration)> {
    let paths = connection.paths();
    let path = paths.iter().find(|path| path.is_selected())?;
    let way = if path.is_relay() {
        Path::Relayed
    } else {
        Path::Direct
    };
    Some((way, path.rtt()))
}

/// Whether the host has closed the connection because it doesn't trust this device.
pub(crate) fn turned_away(connection: &Connection) -> bool {
    matches!(
        connection.close_reason(),
        Some(ConnectionError::ApplicationClosed(closed)) if closed.error_code == NOT_PAIRED
    )
}
