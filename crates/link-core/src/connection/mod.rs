//! The iroh endpoint, which only this module makes, and the codes link closes connections with.

use iroh::{
    Endpoint, RelayMode, SecretKey,
    endpoint::{BindError, VarInt, presets},
};

/// What a host closes a connection with when the device isn't on its roster, or has just been taken off it.
///
/// Codes from `0x6c696e00` to `0x6c696eff` are link's. An app closes its connections with others.
pub const NOT_PAIRED: VarInt = VarInt::from_u32(0x6c69_6e01);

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
