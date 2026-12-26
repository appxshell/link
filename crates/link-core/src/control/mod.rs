//! The control protocol, `xshell/link/ctl/1`: what link says to itself between a host and a device, for as long as both
//! are there. A device learns from it whether its host can be reached now.
//!
//! The messages are in `docs/reference/control.md`. One line of JSON each, on one two-way stream that the device opens.

use std::{error::Error, time::Duration};

use iroh::endpoint::{Connection, RecvStream, SendStream};
use serde::{Deserialize, Serialize};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, BufReader},
    select,
    sync::Notify,
    time::{sleep, timeout},
};

use crate::connection::{DONE, Path, means_not_paired, path_now};

pub(crate) const ALPN: &[u8] = b"xshell/link/ctl/1";

/// How often a device asks its host whether it is there.
const PING: Duration = Duration::from_secs(4);

/// How long a host may say nothing before its device takes it to be gone: long enough for two lost answers.
pub(crate) const SILENCE: Duration = Duration::from_secs(12);

/// The longest line, in bytes.
const MAX_LINE: u64 = 4096;

type BoxError = Box<dyn Error + Send + Sync>;

/// One line. Fields that this version doesn't know are ignored, so that later ones can say more.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Line {
    /// A device asks whether the host is there.
    #[serde(skip_serializing_if = "Option::is_none")]
    ping: Option<u64>,
    /// The host answers with the ping's number.
    #[serde(skip_serializing_if = "Option::is_none")]
    pong: Option<u64>,
}

/// How a device's time with its host ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ended {
    /// The host doesn't trust this device any more.
    NotPaired,
    /// The host left, or has said nothing for too long.
    Gone,
}

/// The host's side: answers a device until it leaves.
pub(crate) async fn answer(connection: &Connection) -> Result<(), BoxError> {
    let (mut send, receive) = connection.accept_bi().await?;
    let mut lines = Lines::new(receive);
    while let Some(line) = lines.next().await? {
        if line.ping.is_some() {
            let pong = Line {
                pong: line.ping,
                ..Line::default()
            };
            say(&mut send, &pong).await?;
        }
    }
    Ok(())
}

/// The device's side: stays with the host until one of them leaves, and calls `online` with the path and its round trip
/// each time the host answers and each time the path changes. Closes the connection.
pub(crate) async fn stay(connection: &Connection, online: impl Fn(Path, Duration)) -> Ended {
    let show = || {
        // Between two paths there is none for a moment.
        if let Some((path, round_trip)) = path_now(connection) {
            online(path, round_trip);
        }
    };
    let answered = Notify::new();
    let talk = async {
        let (mut send, receive) = connection.open_bi().await?;
        let ask = async {
            for number in 1.. {
                let ping = Line {
                    ping: Some(number),
                    ..Line::default()
                };
                say(&mut send, &ping).await?;
                sleep(PING).await;
            }
            Ok::<_, BoxError>(())
        };
        let listen = async {
            let mut lines = Lines::new(receive);
            // Whatever the host says shows that it is there.
            while timeout(SILENCE, lines.next()).await??.is_some() {
                answered.notify_one();
                show();
            }
            Ok::<_, BoxError>(())
        };
        select! { ended = ask => ended, ended = listen => ended }
    };
    let watch = async {
        // Connected is not yet online: the host may be about to turn this device away.
        answered.notified().await;
        let mut paths = connection.paths_stream();
        let mut last = None;
        while let Some(path) = paths
            .wait_any(|path| path.is_selected() && Some(path.id()) != last)
            .await
        {
            last = Some(path.id());
            show();
        }
        // The connection has ended, and `talk` hears why.
        std::future::pending::<()>().await;
    };
    let ended = select! { ended = talk => ended, () = watch => Ok(()) };
    if let Err(error) = ended {
        tracing::debug!(%error, "lost touch with the host");
    }
    let not_paired = connection
        .close_reason()
        .is_some_and(|reason| means_not_paired(&reason));
    connection.close(DONE, b"done");
    if not_paired {
        Ended::NotPaired
    } else {
        Ended::Gone
    }
}

async fn say(send: &mut SendStream, line: &Line) -> Result<(), BoxError> {
    let mut bytes = serde_json::to_vec(line)?;
    bytes.push(b'\n');
    send.write_all(&bytes).await?;
    Ok(())
}

/// The lines the other side says.
#[derive(Debug)]
struct Lines {
    receive: BufReader<RecvStream>,
    line: Vec<u8>,
}

impl Lines {
    fn new(receive: RecvStream) -> Self {
        Self {
            receive: BufReader::new(receive),
            line: Vec::new(),
        }
    }

    /// The next line; `None` when the other side has ended its stream. Not to be dropped halfway: it would lose the
    /// start of a line.
    async fn next(&mut self) -> Result<Option<Line>, BoxError> {
        self.line.clear();
        let mut limited = (&mut self.receive).take(MAX_LINE);
        if limited.read_until(b'\n', &mut self.line).await? == 0 {
            return Ok(None);
        }
        // Cut off at the limit, it is no JSON any more.
        Ok(Some(serde_json::from_slice(&self.line)?))
    }
}
