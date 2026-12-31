//! A device looking for its host on the local network.

use std::{
    collections::BTreeSet,
    error::Error,
    net::{IpAddr, SocketAddr},
    pin::Pin,
    time::Duration,
};

use async_channel::Sender;
use futures_core::Stream;
use iroh::{
    EndpointId,
    address_lookup::{self, AddressLookup, EndpointInfo, Item},
};
use tokio::{select, time::timeout};

use super::name_of;

/// How long one search lasts. A host that is there answers within a second, and a device without a connection begins
/// another search by itself.
const LONGEST: Duration = Duration::from_secs(10);

type Found = Result<Item, address_lookup::Error>;
type BoxError = Box<dyn Error + Send + Sync>;

/// Looks for a host on the local network whenever iroh begins to connect to it, beside the addresses known already.
/// While a device is connected it looks for nothing.
#[derive(Debug)]
pub(crate) struct LocalSearch;

impl AddressLookup for LocalSearch {
    fn resolve(&self, host: EndpointId) -> Option<Pin<Box<dyn Stream<Item = Found> + Send>>> {
        let (found, items) = async_channel::unbounded();
        tokio::spawn(async move {
            let search = timeout(LONGEST, look_for(host, &found));
            select! {
                Ok(Err(error)) = search => {
                    tracing::debug!(%error, "can't look for the host on the local network");
                }
                // iroh needs no more.
                () = found.closed() => {}
                else => {}
            }
        });
        Some(Box::pin(items))
    }
}

/// Phones, and macOS with them, leave asking to the system: on iOS an app may not send multicast itself without a
/// permission that Apple gives out app by app, and on Android the answers don't reach it without a lock. The system tells
/// only addresses, so a host that got neither of its own ports isn't found this way.
#[cfg(any(target_vendor = "apple", target_os = "android"))]
async fn look_for(host: EndpointId, found: &Sender<Found>) -> Result<(), BoxError> {
    use super::ports_of;

    let there = tokio::net::lookup_host((format!("{}.local", name_of(host)), 0)).await?;
    let there = there.flat_map(move |at| ports_of(host).map(|port| SocketAddr::new(at.ip(), port)));
    tell(host, there, found).await
}

/// Elsewhere not every system can ask, so link does.
#[cfg(not(any(target_vendor = "apple", target_os = "android")))]
async fn look_for(host: EndpointId, found: &Sender<Found>) -> Result<(), BoxError> {
    use mdns_sd::ServiceEvent;

    use super::{Mdns, SERVICE};

    let mdns = Mdns::start()?;
    let events = mdns.0.browse(SERVICE)?;
    let name = format!("{}.{SERVICE}", name_of(host));
    while let Ok(event) = events.recv_async().await {
        if let ServiceEvent::ServiceResolved(service) = event
            && service.fullname.eq_ignore_ascii_case(&name)
        {
            let addresses = service.addresses.iter().map(|ip| ip.to_ip_addr());
            let there = addresses.map(|ip| SocketAddr::new(ip, service.port));
            tell(host, there, found).await?;
        }
    }
    Ok(())
}

async fn tell(
    host: EndpointId,
    there: impl Iterator<Item = SocketAddr>,
    found: &Sender<Found>,
) -> Result<(), BoxError> {
    // An address for one link only says nothing without the name of the link, which differs on each computer.
    let there = there.filter(|address| match address.ip() {
        IpAddr::V4(_) => true,
        IpAddr::V6(ip) => !ip.is_unicast_link_local(),
    });
    let there: BTreeSet<SocketAddr> = there.collect();
    if !there.is_empty() {
        let item = Item::new(EndpointInfo::from_parts(host, there.into()), "mdns", None);
        found.send(Ok(item)).await?;
    }
    Ok(())
}
