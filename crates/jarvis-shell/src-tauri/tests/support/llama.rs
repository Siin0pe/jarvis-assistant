//! A fake llama-server and the data folder it serves, for the tests of
//! Jarvis assembled by the shell (JAR-62, JAR-139).

use std::fs;
use std::io;
use std::path::PathBuf;

use async_trait::async_trait;
use jarvis_model::{LaunchSpec, Launcher, ProcessExit, ServerProcess};
use jarvis_storage::DataDir;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio::sync::watch;
use tokio::task::{JoinHandle, JoinSet};

/// What the fake model answers to a request body: the chunks it streams.
pub(crate) type Answer = fn(&str) -> Vec<String>;

/// A fake llama-server: it answers `/health` and streams its [`Answer`] on
/// `/v1/chat/completions`, on the port of the profile. The manager checks
/// that port is free before launching (ADR-0013), so the test cannot hold
/// it meanwhile, as llama-server cannot either.
#[derive(Debug)]
pub(crate) struct FakeLlama(pub Answer);

#[async_trait]
impl Launcher for FakeLlama {
    async fn launch(&self, spec: &LaunchSpec) -> io::Result<Box<dyn ServerProcess>> {
        // A previous server on this port may still be closing its sockets:
        // the manager starts the next one right after a stop. Retry briefly.
        let mut attempt = 0_u32;
        let listener = loop {
            match TcpListener::bind(("127.0.0.1", spec.port)).await {
                Ok(listener) => break listener,
                Err(_) if attempt < 500 => {
                    attempt += 1;
                    tokio::time::sleep(std::time::Duration::from_millis(10)).await;
                }
                Err(err) => return Err(err),
            }
        };
        let reply = self.0;
        let server = tokio::spawn(async move {
            // The connections belong to this task: aborting it drops them,
            // and the port with them (JAR-263).
            let mut connections = JoinSet::new();
            while let Ok((stream, _)) = listener.accept().await {
                connections.spawn(answer(stream, reply));
            }
        });
        let (exit, exited) = watch::channel(false);
        Ok(Box::new(FakeProcess {
            server: Some(server),
            exit,
            exited,
            port: spec.port,
        }))
    }
}

/// Reads one request, then answers it and closes the connection.
async fn answer(stream: tokio::net::TcpStream, reply: Answer) {
    let mut stream = BufReader::new(stream);
    let mut request_line = String::new();
    stream.read_line(&mut request_line).await.unwrap();
    let mut length = 0;
    loop {
        let mut header = String::new();
        stream.read_line(&mut header).await.unwrap();
        let header = header.trim_end();
        if header.is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().unwrap();
        }
    }
    let mut body = vec![0; length];
    stream.read_exact(&mut body).await.unwrap();

    let response = if request_line.starts_with("POST /v1/chat/completions") {
        let mut events = String::new();
        for text in reply(&String::from_utf8_lossy(&body)) {
            let chunk = serde_json::json!({
                "choices": [{ "index": 0, "delta": { "content": text }, "finish_reason": null }]
            });
            events.extend(["data: ", &chunk.to_string(), "\n\n"]);
        }
        let end = serde_json::json!({
            "choices": [{ "index": 0, "delta": {}, "finish_reason": "stop" }]
        });
        events.extend(["data: ", &end.to_string(), "\n\ndata: [DONE]\n\n"]);
        format!(
            "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n{events}"
        )
    } else {
        "HTTP/1.1 200 OK\r\ncontent-length: 15\r\nconnection: close\r\n\r\n{\"status\":\"ok\"}"
            .to_owned()
    };
    stream.write_all(response.as_bytes()).await.unwrap();
}

#[derive(Debug)]
struct FakeProcess {
    server: Option<JoinHandle<()>>,
    exit: watch::Sender<bool>,
    exited: watch::Receiver<bool>,
    port: u16,
}

#[async_trait]
impl ServerProcess for FakeProcess {
    /// Cancel safe: a `watch` change can be awaited again after a drop.
    async fn wait(&mut self) -> ProcessExit {
        while !*self.exited.borrow_and_update() {
            if self.exited.changed().await.is_err() {
                break;
            }
        }
        ProcessExit {
            status: "exit code: 0".to_owned(),
            last_error_line: None,
        }
    }

    async fn kill(&mut self) -> io::Result<()> {
        if let Some(server) = self.server.take() {
            server.abort();
            // Wait for the task to end: its listener and connections are
            // closed then (JAR-263).
            if let Err(error) = server.await {
                debug_assert!(error.is_cancelled(), "the fake server ended: {error}");
            }
        }
        // A closed connection stays in FIN_WAIT for a moment, bound to the
        // same port; the manager binds it again right after a stop. Wait
        // until it can, so `stop` returns a server that is really gone.
        for _ in 0..500 {
            if std::net::TcpListener::bind(("127.0.0.1", self.port)).is_ok() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        self.exit.send_replace(true);
        Ok(())
    }
}

/// A data folder with `config.toml` naming one profile on a free port, its
/// model file, and a stand-in for the llama-server program.
pub(crate) struct Setup {
    _temp: tempfile::TempDir,
    pub(crate) data: DataDir,
    pub(crate) program: PathBuf,
}

/// `JARVIS_TEST_VOICE_FR_ID`, a French voice of `models.lock` for the run to
/// speak with: on a machine where the default voice is far slower than real
/// time, its synthesis starves the listening the recette measures (JAR-165).
fn voice_setting() -> String {
    std::env::var("JARVIS_TEST_VOICE_FR_ID").map_or_else(
        |_unset| String::new(),
        |id| format!("[settings.voices]\nfr = {id:?}\n"),
    )
}

pub(crate) fn setup() -> Setup {
    let temp = tempfile::tempdir().unwrap();
    let data = DataDir::new(temp.path().join("data"));
    data.create().unwrap();
    let port = super::port::free();
    fs::write(
        data.config_file(),
        format!(
            "[[profiles]]\nname = \"standard\"\nkind = \"standard\"\n\
             baseUrl = \"http://127.0.0.1:{port}\"\nmodel = \"model.gguf\"\n\
             ctxSize = 4096\nlocal = true\n{}",
            voice_setting()
        ),
    )
    .unwrap();
    fs::write(data.models_dir().join("model.gguf"), "").unwrap();
    let program = temp.path().join("llama-server.exe");
    fs::write(&program, "").unwrap();
    Setup {
        _temp: temp,
        data,
        program,
    }
}
