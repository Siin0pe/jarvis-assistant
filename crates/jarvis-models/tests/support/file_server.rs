//! A small HTTP file server on the loopback interface, for the download
//! tests: it serves fixed bytes, honours `Range` unless told not to, and
//! can cut a body short.

#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions, each test file using part of it"
)]

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

/// How the server answers.
#[derive(Debug, Default)]
pub(crate) struct Behaviour {
    /// Answers `200` with the whole file even when asked for a range.
    pub(crate) ignore_range: bool,
    /// Closes the connection after this many body bytes, once.
    pub(crate) cut_after: Option<usize>,
    /// Answers `416 Range Not Satisfiable` to a request with a range.
    pub(crate) refuse_range: bool,
    /// After `cut_after` bytes, keeps the connection open without sending
    /// anything more, instead of closing it.
    pub(crate) stall: bool,
}

#[derive(Debug, Default)]
struct State {
    files: HashMap<String, Vec<u8>>,
    /// Paths answered with a `302` to another address.
    redirects: HashMap<String, String>,
    behaviour: Behaviour,
    /// The `Range` header of each request, `None` when absent.
    ranges: Vec<Option<String>>,
}

#[derive(Debug, Clone)]
pub(crate) struct FileServer {
    base: String,
    state: Arc<Mutex<State>>,
}

impl FileServer {
    pub(crate) async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let state = Arc::new(Mutex::new(State::default()));
        let shared = Arc::clone(&state);
        tokio::spawn(async move {
            loop {
                let (stream, _) = listener.accept().await.unwrap();
                tokio::spawn(serve(stream, Arc::clone(&shared)));
            }
        });
        Self { base, state }
    }

    /// Serves `bytes` at `/<name>` and returns its address.
    pub(crate) fn put(&self, name: &str, bytes: Vec<u8>) -> String {
        self.state
            .lock()
            .unwrap()
            .files
            .insert(format!("/{name}"), bytes);
        format!("{}/{name}", self.base)
    }

    /// Redirects `/<name>` to `location` and returns its address.
    pub(crate) fn redirect(&self, name: &str, location: &str) -> String {
        self.state
            .lock()
            .unwrap()
            .redirects
            .insert(format!("/{name}"), location.to_owned());
        format!("{}/{name}", self.base)
    }

    pub(crate) fn set(&self, behaviour: Behaviour) {
        self.state.lock().unwrap().behaviour = behaviour;
    }

    /// The `Range` header of every request so far.
    pub(crate) fn ranges(&self) -> Vec<Option<String>> {
        self.state.lock().unwrap().ranges.clone()
    }
}

async fn serve(mut stream: TcpStream, state: Arc<Mutex<State>>) {
    let mut request = Vec::new();
    let mut buffer = [0; 1024];
    while !request.windows(4).any(|w| w == b"\r\n\r\n") {
        let read = stream.read(&mut buffer).await.unwrap();
        if read == 0 {
            return;
        }
        request.extend_from_slice(&buffer[..read]);
    }
    let request = String::from_utf8(request).unwrap();
    let path = request.split_whitespace().nth(1).unwrap().to_owned();
    let range = request.lines().find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.eq_ignore_ascii_case("range")
            .then(|| value.trim().to_owned())
    });

    let mut stall = false;
    let (head, body) = 'answer: {
        let mut state = state.lock().unwrap();
        state.ranges.push(range.clone());
        if let Some(location) = state.redirects.get(&path) {
            let head = format!(
                "HTTP/1.1 302 Found\r\nlocation: {location}\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
            );
            break 'answer (head, Vec::new());
        }
        if range.is_some() && state.behaviour.refuse_range {
            let head = "HTTP/1.1 416 Range Not Satisfiable\r\ncontent-length: 0\r\nconnection: close\r\n\r\n";
            break 'answer (head.to_owned(), Vec::new());
        }
        let Some(file) = state.files.get(&path).cloned() else {
            let head = "HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n";
            break 'answer (head.to_owned(), Vec::new());
        };
        let start = range
            .filter(|_| !state.behaviour.ignore_range)
            .and_then(|range| {
                range
                    .strip_prefix("bytes=")?
                    .strip_suffix('-')?
                    .parse()
                    .ok()
            });
        let (status, body, extra) = match start {
            Some(start) => (
                "206 Partial Content",
                file[start..].to_vec(),
                format!(
                    "content-range: bytes {start}-{}/{}\r\n",
                    file.len() - 1,
                    file.len()
                ),
            ),
            None => ("200 OK", file, String::new()),
        };
        let head = format!(
            "HTTP/1.1 {status}\r\ncontent-length: {}\r\n{extra}connection: close\r\n\r\n",
            body.len()
        );
        let body = match state.behaviour.cut_after.take() {
            Some(cut) => body[..cut].to_vec(),
            None => body,
        };
        stall = state.behaviour.stall;
        (head, body)
    };
    // A closed connection while writing is the client's business.
    if stream.write_all(head.as_bytes()).await.is_ok() && stream.write_all(&body).await.is_ok() {
        if stall {
            // Longer than any test: the client must give up first.
            tokio::time::sleep(std::time::Duration::from_secs(600)).await;
        }
        let _flushed = stream.shutdown().await;
    }
}
