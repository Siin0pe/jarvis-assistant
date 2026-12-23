//! A fake llama-server for the shell's tests: it answers
//! `/health`, and streams on `/v1/chat/completions` an answer chosen from
//! the request, as an OpenAI-compatible server does.
//!
//! - A request that carries a tool's result gets [`AFTER_TOOL`], or
//!   [`REFUSED`] when the user refused the call.
//! - « Montre … » gets one call of the core's `ui.show`, so a card opens
//!   when the tool is set to « Demander ».
//! - « Perroquet … » gets one call of the test plugin's `echo.say`.
//! - « Raconte … » gets [`SLOW_WORDS`], one word every [`SLOW_PACE`], for an
//!   interruption mid-answer.
//! - Anything else gets [`ANSWER`], in two chunks.

#![expect(
    clippy::unwrap_used,
    reason = "test support code: a failed unwrap is a failed test"
)]

use std::io;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use jarvis_model::{DeviceListing, LaunchSpec, Launcher, ProcessExit, ServerProcess};
use parking_lot::Mutex;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Notify, watch};
use tokio::task::{JoinHandle, JoinSet};

/// The answer to an ordinary request, in two stream chunks.
pub(crate) const ANSWER: [&str; 2] = ["Bonjour, ", "je suis Jarvis."];

/// The answer once the tool ran.
pub(crate) const AFTER_TOOL: &str = "C'est affiché.";

/// The answer once the user refused the call: never shown (JAR-500).
const REFUSED: &str = "D'accord, je n'affiche rien.";

/// The long answer, one word at a time.
pub(crate) const SLOW_WORDS: usize = 200;

/// The pause between two words of the long answer.
pub(crate) const SLOW_PACE: Duration = Duration::from_millis(50);

/// What a fake model answers to a request body: the chunks it streams.
pub(crate) type Answer = fn(&str) -> Vec<String>;

/// The fake launcher: the manager starts it as it would llama-server. It
/// checks the port is free before launching (ADR-0013), so the test cannot
/// hold it meanwhile, as llama-server cannot either.
#[derive(Debug, Clone, Default)]
pub(crate) struct FakeLlama {
    /// Still loading its model: `/health` answers 503 for ever.
    pub(crate) loading: bool,
    /// A fixed answer, instead of the replies scripted by [`Reply`].
    pub(crate) answer: Option<Answer>,
    /// A graphics card, listed when the test says so; no card without it.
    pub(crate) card: Option<Arc<HeldCard>>,
    /// The arguments of the last launch.
    pub(crate) launched: Arc<Mutex<Vec<String>>>,
}

/// A list of one card, held until the test lets it go.
#[derive(Debug, Default)]
pub(crate) struct HeldCard {
    /// Told when the list is asked for.
    pub(crate) asked: Notify,
    /// What the list waits for.
    pub(crate) given: Notify,
}

#[async_trait]
impl Launcher for FakeLlama {
    /// No graphics card unless the test gives one, on any machine that runs
    /// the tests.
    async fn list_devices(&self, _program: &Path) -> io::Result<DeviceListing> {
        if let Some(card) = &self.card {
            card.asked.notify_one();
            card.given.notified().await;
            return Ok(DeviceListing {
                stdout: "Available devices:\n  \
                         Vulkan0: AMD Radeon RX 6800 XT (16368 MiB, 15000 MiB free)\n"
                    .to_owned(),
                stderr: "ggml_vulkan: 0 = AMD Radeon RX 6800 XT (AMD) | uma: 0 | rebar: 1\n"
                    .to_owned(),
            });
        }
        Ok(DeviceListing {
            stdout: "Available devices:\n  (none)\n".to_owned(),
            stderr: String::new(),
        })
    }

    async fn launch(&self, spec: &LaunchSpec) -> io::Result<Box<dyn ServerProcess>> {
        *self.launched.lock() = spec
            .args
            .iter()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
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
        let loading = self.loading;
        let answer = self.answer;
        let server = tokio::spawn(async move {
            // The connections belong to this task: aborting it drops them,
            // and the port with them.
            let mut connections = JoinSet::new();
            while let Ok((stream, _)) = listener.accept().await {
                connections.spawn(serve(stream, loading, answer));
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

/// What the fake streams for one request.
enum Reply {
    Chunks(Vec<String>),
    /// One tool call: the tool and its arguments.
    Call(&'static str, &'static str),
    Slow,
}

impl Reply {
    fn of(body: &str) -> Self {
        let request: serde_json::Value = serde_json::from_str(body).unwrap();
        let messages = request["messages"].as_array().cloned().unwrap_or_default();
        if let Some(result) = messages
            .iter()
            .rev()
            .find(|message| message["role"] == "tool")
        {
            let refused = result["content"].to_string().contains("the user refused");
            return Self::Chunks(
                if refused { &[REFUSED] } else { &[AFTER_TOOL] }
                    .iter()
                    .map(|chunk| (*chunk).to_owned())
                    .collect(),
            );
        }
        let last_user = messages
            .iter()
            .rev()
            .find(|message| message["role"] == "user")
            .map(|message| message["content"].to_string())
            .unwrap_or_default();
        if last_user.contains("Montre") {
            Self::Call("ui.show", r#"{"view":"fullscreen"}"#)
        } else if last_user.contains("Perroquet") {
            Self::Call("echo.say", r#"{"text":"coco"}"#)
        } else if last_user.contains("Raconte") {
            Self::Slow
        } else {
            Self::Chunks(ANSWER.iter().map(|chunk| (*chunk).to_owned()).collect())
        }
    }
}

/// One `data:` line of a chat stream.
fn data(delta: &serde_json::Value, finish: Option<&str>) -> String {
    let chunk = serde_json::json!({
        "choices": [{ "index": 0, "delta": delta, "finish_reason": finish }]
    });
    format!("data: {chunk}\n\n")
}

/// The last `data:` line before `[DONE]`, with its finish reason.
fn finish(reason: &str) -> String {
    data(&serde_json::json!({}), Some(reason))
}

fn text(text: &str) -> String {
    data(&serde_json::json!({ "content": text }), None)
}

/// Reads one request, then answers it and closes the connection. A client
/// that leaves mid-answer (an interruption) ends the answer.
async fn serve(stream: TcpStream, loading: bool, answer: Option<Answer>) {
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

    if !request_line.starts_with("POST /v1/chat/completions") {
        // llama-server's answers while it loads, and once ready.
        let health = if loading {
            "HTTP/1.1 503 Service Unavailable\r\ncontent-length: 42\r\nconnection: close\r\n\r\n\
             {\"error\":{\"code\":503,\"message\":\"Loading\"}}"
        } else {
            "HTTP/1.1 200 OK\r\ncontent-length: 15\r\nconnection: close\r\n\r\n{\"status\":\"ok\"}"
        };
        stream.write_all(health.as_bytes()).await.unwrap();
        return;
    }
    let head = "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n";
    // A client gone (an interrupted turn stops reading) ends the answer.
    if stream.write_all(head.as_bytes()).await.is_err() {
        return;
    }
    let mut out = String::new();
    let reply = match answer {
        Some(answer) => Reply::Chunks(answer(&String::from_utf8(body).unwrap())),
        None => Reply::of(&String::from_utf8(body).unwrap()),
    };
    match reply {
        Reply::Chunks(chunks) => {
            out.extend(chunks.iter().map(|chunk| text(chunk)));
            out.push_str(&finish("stop"));
        }
        Reply::Call(name, arguments) => {
            let call = serde_json::json!({ "tool_calls": [{
                "index": 0,
                "id": "call_0",
                "type": "function",
                "function": { "name": name, "arguments": arguments },
            }]});
            out.push_str(&data(&call, None));
            out.push_str(&finish("tool_calls"));
        }
        Reply::Slow => {
            for word in 0..SLOW_WORDS {
                let line = text(&format!("mot{word} "));
                if stream.write_all(line.as_bytes()).await.is_err() {
                    return;
                }
                tokio::time::sleep(SLOW_PACE).await;
            }
            out.push_str(&finish("stop"));
        }
    }
    out.push_str("data: [DONE]\n\n");
    if stream.write_all(out.as_bytes()).await.is_err() {
        // Gone before the end: nothing left to do.
    }
}

/// The fake server's process: killing it stops the server.
#[derive(Debug)]
struct FakeProcess {
    server: Option<JoinHandle<()>>,
    exit: watch::Sender<bool>,
    exited: watch::Receiver<bool>,
    port: u16,
}

#[async_trait]
impl ServerProcess for FakeProcess {
    fn id(&self) -> Option<u32> {
        None
    }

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
            // closed then, and a test starts Jarvis again at once on the
            // same port.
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
