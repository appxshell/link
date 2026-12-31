//! An embedding program needs no iroh dependency of its own.

use xshell_link_rust::iroh::{Endpoint, RelayMode, endpoint::presets};

#[tokio::test]
async fn an_endpoint_starts_and_stops_through_the_reexport() {
    let endpoint = Endpoint::builder(presets::Minimal)
        .relay_mode(RelayMode::Disabled)
        .bind()
        .await
        .expect("an endpoint binds with no relay and no discovery");
    assert!(
        !endpoint.bound_sockets().is_empty(),
        "it listens on at least one socket"
    );
    endpoint.close().await;
    assert!(endpoint.is_closed());
}
