//! A discovery service in this process, for the tests of every crate here. It does what link needs of `iroh-dns-server`,
//! by that program's rules: it keeps the record with the latest date for each key, says "stored" even when that is
//! another, and has no answer for a key without one. Real ones also check signatures, which link does itself.

#![allow(dead_code, reason = "each test file uses a part of it")]

use std::{
    collections::HashMap,
    net::Ipv4Addr,
    sync::{Arc, Mutex},
};

use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::{TcpListener, TcpStream},
};
use tokio_util::task::AbortOnDropHandle;

/// The signature in front of a record's date.
const SIGNATURE: usize = 64;

/// It runs until this is dropped.
pub struct DiscoveryService {
    pub address: String,
    pub records: Records,
    _serving: AbortOnDropHandle<()>,
}

/// The records by their keys, in the form they are sent in: signature, date and what they say.
#[derive(Clone, Default)]
pub struct Records(Arc<Mutex<HashMap<String, Vec<u8>>>>);

/// What somebody does to the records just before a request is answered: `GET` or `PUT`, and the key. With `true` the
/// service then says that it had too many requests.
type Meddler = Arc<dyn Fn(&Records, &str, &str) -> bool + Send + Sync>;

impl Records {
    pub fn get(&self, key: &str) -> Option<Vec<u8>> {
        self.0.lock().unwrap().get(key).cloned()
    }

    /// Keeps `record` unless the one there is of a later date.
    pub fn put(&self, key: &str, record: Vec<u8>) {
        let date = |record: &[u8]| -> [u8; 8] { record[SIGNATURE..][..8].try_into().unwrap() };
        let mut records = self.0.lock().unwrap();
        let older = records
            .get(key)
            .is_some_and(|kept| date(kept) >= date(&record));
        if !older {
            records.insert(key.to_owned(), record);
        }
    }

    pub fn remove(&self, key: &str) {
        self.0.lock().unwrap().remove(key);
    }
}

impl DiscoveryService {
    pub async fn start() -> Self {
        Self::start_with(Arc::new(|_: &Records, _: &str, _: &str| false)).await
    }

    pub async fn start_with(meddler: Meddler) -> Self {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let records = Records::default();
        let kept = records.clone();
        let serving = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let (kept, meddler) = (kept.clone(), Arc::clone(&meddler));
                // An error is a client that has left.
                tokio::spawn(async move { answer(stream, &kept, &meddler).await.ok() });
            }
        });
        Self {
            address,
            records,
            _serving: AbortOnDropHandle::new(serving),
        }
    }
}

async fn answer(stream: TcpStream, records: &Records, meddler: &Meddler) -> std::io::Result<()> {
    let mut stream = BufReader::new(stream);
    let mut request = String::new();
    stream.read_line(&mut request).await?;
    let mut length = 0;
    loop {
        let mut header = String::new();
        stream.read_line(&mut header).await?;
        if header.trim().is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().unwrap();
        }
    }
    let mut body = vec![0; length];
    stream.read_exact(&mut body).await?;

    let mut words = request.split(' ');
    let (method, path) = (words.next().unwrap(), words.next().unwrap());
    let (status, body) = match path.strip_prefix("/pkarr/") {
        Some(key) if meddler(records, method, key) => ("429 Too Many Requests", Vec::new()),
        Some(key) if method == "PUT" => {
            records.put(key, body);
            ("204 No Content", Vec::new())
        }
        Some(key) => match records.get(key) {
            Some(record) => ("200 OK", record),
            None => ("404 Not Found", Vec::new()),
        },
        None => ("404 Not Found", Vec::new()),
    };
    let length = body.len();
    let head =
        format!("HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n");
    stream.write_all(head.as_bytes()).await?;
    stream.write_all(&body).await?;
    stream.flush().await
}
