//! The iroh endpoint, which only this module makes, the codes link closes connections with, and the path a connection
//! takes.

use std::{
    net::{Ipv4Addr, Ipv6Addr},
    time::Duration,
};

use iroh::{
    Endpoint, RelayMode, SecretKey,
    endpoint::{BindError, BindOpts, Builder, Connection, ConnectionError, VarInt, presets},
};

use crate::discovery::{LocalSearch, port_of};

/// What a host closes a connection with when the device isn't on its roster, or has just been taken off it.
///
/// Codes from `0x6c696e00` to `0x6c696eff` are link's. An app closes its connections with others.
pub const NOT_PAIRED: VarInt = VarInt::from_u32(0x6c69_6e01);

/// Closes a connection that has done its work.
pub(crate) const DONE: VarInt = VarInt::from_u32(0);

/// The start of every ALPN that is link's own.
pub(crate) const RESERVED_ALPNS: &[u8] = b"xshell/link/";

/// Opens the endpoint of a client. It uses the relays given and looks for hosts on the local network, beside the
/// addresses it is given. Nobody can connect to it.
pub(crate) async fn open_client_endpoint(
    key: SecretKey,
    relays: RelayMode,
) -> Result<Endpoint, BindError> {
    builder(key, relays, Vec::new())
        .address_lookup(LocalSearch)
        .bind()
        .await
}

/// Opens the endpoint of a host, which can be reached only by who has its address, on the same port at every start unless another program has it. A device on the same
/// network then finds the host again where it was, with no relay in between.
pub(crate) async fn open_host_endpoint(
    key: SecretKey,
    relays: RelayMode,
    alpns: Vec<Vec<u8>>,
) -> Result<Endpoint, BindError> {
    let port = port_of(key.public());
    let on_port = builder(key.clone(), relays.clone(), alpns.clone())
        .bind_addr((Ipv4Addr::UNSPECIFIED, port))
        .and_then(|builder| {
            // As iroh does without a port: not every computer has IPv6.
            let optional = BindOpts::default().set_is_required(false);
            builder.bind_addr_with_opts((Ipv6Addr::UNSPECIFIED, port), optional)
        });
    if let Ok(builder) = on_port {
        match builder.bind().await {
            Ok(endpoint) => return Ok(endpoint),
            Err(error) => tracing::debug!(%error, port, "the host's own port isn't free"),
        }
    }
    builder(key, relays, alpns).bind().await
}

fn builder(key: SecretKey, relays: RelayMode, alpns: Vec<Vec<u8>>) -> Builder {
    Endpoint::builder(presets::Minimal)
        .secret_key(key)
        .relay_mode(relays)
        .alpns(alpns)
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

/// Whether a connection ended because the host doesn't trust this device.
pub(crate) fn means_not_paired(error: &ConnectionError) -> bool {
    matches!(error, ConnectionError::ApplicationClosed(closed) if closed.error_code == NOT_PAIRED)
}
