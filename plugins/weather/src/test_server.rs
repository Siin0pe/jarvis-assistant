//! Open-Meteo on this machine, for the tests: it answers both addresses and
//! keeps the request lines it got.

use std::sync::Arc;

use parking_lot::Mutex;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;

use crate::client::Config;

#[derive(Default)]
struct State {
    requests: Vec<String>,
    status: Option<&'static str>,
    no_place: bool,
    several: bool,
}

pub(crate) struct Server {
    address: String,
    state: Arc<Mutex<State>>,
}

impl Server {
    pub(crate) async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let state = Arc::new(Mutex::new(State::default()));
        let served = Arc::clone(&state);
        tokio::spawn(async move {
            loop {
                let (mut socket, _) = listener.accept().await.unwrap();
                // A GET has no body: the headers' end is the request's end.
                let mut request = Vec::new();
                let mut chunk = [0; 1024];
                while !request.windows(4).any(|end| end == b"\r\n\r\n") {
                    let read = socket.read(&mut chunk).await.unwrap();
                    if read == 0 {
                        break;
                    }
                    request.extend_from_slice(&chunk[..read]);
                }
                let request = String::from_utf8_lossy(&request);
                let line = request.lines().next().unwrap_or_default().to_owned();
                let response = {
                    let mut state = served.lock();
                    let body = if !line.contains("/search") {
                        r#"{"current":{"temperature_2m":4.2,"weather_code":3}}"#
                    } else if state.no_place {
                        "{}"
                    } else if state.several {
                        r#"{"results":[{"name":"Saint-Denis","latitude":-20.9,"longitude":55.5,"admin1":"La Réunion","country":"France"},{"name":"Saint-Denis","latitude":48.9,"longitude":2.3,"admin1":"Île-de-France","country":"France"}]}"#
                    } else {
                        r#"{"results":[{"name":"Lyon","latitude":45.7,"longitude":4.8,"country":"France"}]}"#
                    };
                    let status = state.status.unwrap_or("200 OK");
                    state.requests.push(line);
                    format!(
                        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    )
                };
                socket.write_all(response.as_bytes()).await.unwrap();
            }
        });
        Self { address, state }
    }

    pub(crate) fn config(&self) -> Config {
        Config {
            geocoding: format!("{}/search", self.address),
            forecast: format!("{}/forecast", self.address),
            https_only: false,
        }
    }

    /// The status line, and any header after it, of the next answers.
    pub(crate) fn answer_status(&self, status: &'static str) {
        self.state.lock().status = Some(status);
    }

    pub(crate) fn find_no_place(&self) {
        self.state.lock().no_place = true;
    }

    pub(crate) fn find_several(&self) {
        self.state.lock().several = true;
    }

    pub(crate) fn requests(&self) -> Vec<String> {
        self.state.lock().requests.clone()
    }
}
