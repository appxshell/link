//! What link's own protocols say on a stream: one line of JSON each.

use std::error::Error;

use iroh::endpoint::{RecvStream, SendStream};
use serde::{Serialize, de::DeserializeOwned};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};

/// The longest line, in bytes.
const MAX_LINE: u64 = 4096;

type BoxError = Box<dyn Error + Send + Sync>;

pub(crate) async fn say(send: &mut SendStream, line: &impl Serialize) -> Result<(), BoxError> {
    let mut bytes = serde_json::to_vec(line)?;
    bytes.push(b'\n');
    send.write_all(&bytes).await?;
    Ok(())
}

/// The lines the other side says.
#[derive(Debug)]
pub(crate) struct Lines {
    receive: BufReader<RecvStream>,
    line: Vec<u8>,
}

impl Lines {
    pub(crate) fn new(receive: RecvStream) -> Self {
        Self {
            receive: BufReader::new(receive),
            line: Vec::new(),
        }
    }

    /// The next line; `None` when the other side has ended its stream. Not to be dropped halfway: it would lose the
    /// start of a line.
    pub(crate) async fn next<T: DeserializeOwned>(&mut self) -> Result<Option<T>, BoxError> {
        self.line.clear();
        let mut limited = (&mut self.receive).take(MAX_LINE);
        if limited.read_until(b'\n', &mut self.line).await? == 0 {
            return Ok(None);
        }
        // Cut off at the limit, it is no JSON any more.
        Ok(Some(serde_json::from_slice(&self.line)?))
    }
}
