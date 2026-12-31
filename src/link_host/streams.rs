//! The streams that devices open on the app's own protocols, one after another.

use std::sync::Arc;

use async_channel::Sender;
use nsh_core::prelude::*;
use tokio::task::JoinSet;
use xshell_link_core::{
    DeviceConnection, Host,
    iroh::{
        EndpointId,
        endpoint::{RecvStream, SendStream},
    },
};

use super::Device;
use crate::stream::LinkStream;

/// A stream that waits for the app.
pub(super) struct Arrival {
    device: EndpointId,
    protocol: String,
    stream: (SendStream, RecvStream),
}

/// Takes the devices' connections until the host has stopped, and hands on the streams on each. A device whose streams
/// aren't taken holds up no other.
pub(super) async fn accept(host: Arc<Host>, arrivals: Sender<Arrival>) {
    let mut connections = JoinSet::new();
    while let Some(connection) = host.accept().await {
        connections.spawn(hand_on(connection, arrivals.clone()));
        // Lets go of those that have ended.
        while connections.try_join_next().is_some() {}
    }
}

async fn hand_on(
    DeviceConnection {
        device, connection, ..
    }: DeviceConnection,
    arrivals: Sender<Arrival>,
) {
    let protocol = String::from_utf8_lossy(connection.alpn()).into_owned();
    while let Ok(stream) = connection.accept_bi().await {
        let arrival = Arrival {
            device: device.id,
            protocol: protocol.clone(),
            stream,
        };
        if arrivals.send(arrival).await.is_err() {
            return;
        }
    }
}

/// A stream that a device has opened.
#[class(interface)]
pub struct IncomingStream {
    device: Device,
    protocol: String,
    stream: Instance<LinkStream>,
}

impl IncomingStream {
    /// `None` when the device was revoked while the stream waited.
    pub(super) fn new(host: &Host, arrival: Arrival) -> Option<Self> {
        let device = host
            .devices()
            .into_iter()
            .find(|device| device.id == arrival.device)?;
        Some(Self {
            device: Device::seen(host, device),
            protocol: arrival.protocol,
            stream: Instance::new(LinkStream::new(arrival.stream)),
        })
    }
}

#[class]
impl IncomingStream {
    /// The device that opened it.
    #[getter]
    pub fn device(&self) -> Device {
        self.device.clone()
    }

    /// The protocol it is on, one of the app's own.
    #[getter]
    pub fn protocol(&self) -> String {
        self.protocol.clone()
    }

    /// The stream itself.
    #[getter]
    pub fn stream(&self) -> Instance<LinkStream> {
        self.stream.clone()
    }
}
