//! A fake llama-server for the supervision tests, no binary, no GPU: the
//! launcher answers `/health` on the requested port as scripted and lets a
//! test make the "process" crash.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]
use std::io;
use std::path::Path;
use std::sync::Arc;

use parking_lot::Mutex;

use async_trait::async_trait;
use jarvis_model::{DeviceListing, LaunchSpec, Launcher, ProcessExit, ServerProcess};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

/// The last error line of every fake process: it may hold user content, so
/// it must reach the `down` reason but never a log line.
pub(crate) const ERROR_LINE: &str = "stderr-marker-7f3a: the user's prompt";

/// The start of a streamed answer: one piece of text, and no end.
const STALLED_ANSWER: &str = "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\n\r\n\
    data: {\"choices\":[{\"index\":0,\"delta\":{\"content\":\"Bon\"},\"finish_reason\":null}]}\n\n";

/// The vectors of two texts, out of order.
const TWO_EMBEDDINGS: &str = r#"{"object":"list","data":[{"index":1,"embedding":[0.0,2.0]},{"index":0,"embedding":[1.0,0.0]}]}"#;

/// The id every fake process gives.
pub(crate) const FAKE_PROCESS: u32 = 4_242;

/// What the fake `/health` answers once the loading polls are used up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Answer {
    Ok,
    Loading,
    Broken,
    /// Accepts the connection and never answers, like a frozen server.
    Hang,
    /// Accepts the connection and closes it without answering, as a process
    /// that stopped listening would.
    Refuse,
    /// Answers `/health`, never a chat request, like a server whose
    /// inference is stuck.
    Mute,
    /// Answers `/health`, and a chat request with one piece of answer, then
    /// nothing.
    Stall,
    /// Answers every request with the vectors of two texts, the second first.
    Embeddings,
}

#[derive(Debug)]
pub(crate) struct FakeState {
    pub(crate) launches: Vec<LaunchSpec>,
    /// What the program lists as its devices; `None`, it fails.
    pub(crate) devices: Option<DeviceListing>,
    /// The program never ends its listing.
    pub(crate) listing_hangs: bool,
    pub(crate) listings: u32,
    /// 503 answers before `answer`, for each launch.
    pub(crate) loading_polls: u32,
    pub(crate) answer: Answer,
    /// Launches after this many exit at once.
    pub(crate) exit_after: Option<usize>,
    /// How a process that exits says it did: its status and its last error
    /// line.
    pub(crate) exit: (String, Option<String>),
    /// Every launch fails with an I/O error, as a missing program would.
    pub(crate) fail_launch: bool,
    /// `kill` answers an I/O error.
    pub(crate) kill_fails: bool,
    /// A gate a test can set to keep the next `kill` in flight until it
    /// opens.
    kill_gate: Option<oneshot::Receiver<()>>,
    pub(crate) kills: u32,
    /// Chat requests taken and left without an end.
    pub(crate) unanswered: u32,
    crash: Option<oneshot::Sender<()>>,
    /// 503 answers left before `answer`, for the running launch.
    pub(crate) polls_left: u32,
}

#[derive(Debug, Clone)]
pub(crate) struct FakeLauncher(Arc<Mutex<FakeState>>);

impl FakeLauncher {
    pub(crate) fn new() -> Self {
        Self(Arc::new(Mutex::new(FakeState {
            launches: Vec::new(),
            devices: None,
            listing_hangs: false,
            listings: 0,
            loading_polls: 2,
            answer: Answer::Ok,
            exit_after: None,
            exit: ("exit code: 3".to_owned(), Some(ERROR_LINE.to_owned())),
            fail_launch: false,
            kill_fails: false,
            kill_gate: None,
            kills: 0,
            unanswered: 0,
            crash: None,
            polls_left: 0,
        })))
    }

    pub(crate) fn state(&self) -> parking_lot::MutexGuard<'_, FakeState> {
        self.0.lock()
    }

    pub(crate) fn launches(&self) -> usize {
        self.state().launches.len()
    }

    /// Keeps the next `kill` from returning until the returned sender is used
    /// or dropped, so a test can see a kill that does not come back at once.
    pub(crate) fn hold_next_kill(&self) -> oneshot::Sender<()> {
        let (release, gate) = oneshot::channel();
        self.state().kill_gate = Some(gate);
        release
    }

    /// Makes the current process exit.
    pub(crate) fn crash(&self) {
        let crash = self.state().crash.take().expect("no running process");
        crash.send(()).unwrap();
    }
}

#[async_trait]
impl Launcher for FakeLauncher {
    async fn list_devices(&self, _program: &Path) -> io::Result<DeviceListing> {
        let (devices, hangs) = {
            let mut state = self.state();
            state.listings += 1;
            (state.devices.clone(), state.listing_hangs)
        };
        if hangs {
            std::future::pending::<()>().await;
        }
        devices.ok_or_else(|| io::Error::other("exit code: 1"))
    }

    async fn launch(&self, spec: &LaunchSpec) -> io::Result<Box<dyn ServerProcess>> {
        let (exits_at_once, fails, exit) = {
            let mut state = self.state();
            state.launches.push(spec.clone());
            state.polls_left = state.loading_polls;
            (
                state
                    .exit_after
                    .is_some_and(|after| state.launches.len() > after),
                state.fail_launch,
                state.exit.clone(),
            )
        };
        if fails {
            return Err(io::Error::other("no llama-server here"));
        }
        if exits_at_once {
            return Ok(Box::new(FakeProcess {
                crashed: None,
                server: None,
                exit,
            }));
        }
        let listener = TcpListener::bind(("127.0.0.1", spec.port)).await?;
        let state = Arc::clone(&self.0);
        let server = tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let mut request = [0_u8; 1024];
                // The request only has to arrive: its content and length
                // do not change the answer.
                let _arrived = stream.read(&mut request).await;
                let health = request.starts_with(b"GET /health");
                let mut body = "{}";
                let (status, refuse, piece) = {
                    let mut state = state.lock();
                    if state.polls_left > 0 {
                        state.polls_left -= 1;
                        (Some("503 Service Unavailable"), false, None)
                    } else {
                        let answer = state.answer;
                        match answer {
                            Answer::Mute | Answer::Stall if health => (Some("200 OK"), false, None),
                            Answer::Mute => {
                                state.unanswered += 1;
                                (None, false, None)
                            }
                            Answer::Stall => {
                                state.unanswered += 1;
                                (None, false, Some(STALLED_ANSWER))
                            }
                            Answer::Ok => (Some("200 OK"), false, None),
                            Answer::Embeddings => {
                                body = TWO_EMBEDDINGS;
                                (Some("200 OK"), false, None)
                            }
                            Answer::Loading => (Some("503 Service Unavailable"), false, None),
                            Answer::Broken => (Some("500 Internal Server Error"), false, None),
                            Answer::Hang => (None, false, None),
                            Answer::Refuse => (None, true, None),
                        }
                    }
                };
                if refuse {
                    drop(stream);
                    continue;
                }
                let Some(status) = status else {
                    // Keeps the connection open without ending an answer.
                    tokio::spawn(async move {
                        if let Some(piece) = piece {
                            // The client may have gone: nothing to answer then.
                            stream.write_all(piece.as_bytes()).await.ok();
                        }
                        let _stream = stream;
                        std::future::pending::<()>().await;
                    });
                    continue;
                };
                let response = format!(
                    "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                // The client may have gone: nothing to answer then.
                stream.write_all(response.as_bytes()).await.ok();
            }
        });
        let (crash, crashed) = oneshot::channel();
        self.state().crash = Some(crash);
        Ok(Box::new(FakeProcess {
            crashed: Some(crashed),
            server: Some((server, Arc::clone(&self.0))),
            exit,
        }))
    }
}

#[derive(Debug)]
struct FakeProcess {
    /// `None`: a process that has exited (or never ran).
    crashed: Option<oneshot::Receiver<()>>,
    /// `None` once the fake server is shut.
    server: Option<(JoinHandle<()>, Arc<Mutex<FakeState>>)>,
    /// What `wait` says of the exit.
    exit: (String, Option<String>),
}

impl FakeProcess {
    /// Stops answering and frees the port, as a dead process would.
    ///
    /// Cancel safe like the trait asks: a finished handle is cleared in the
    /// same poll it completes, so it is never awaited twice.
    async fn shut(&mut self) {
        if let Some((server, _)) = self.server.as_mut() {
            server.abort();
            // Aborted just above: its end is a cancellation.
            server.await.ok();
            self.server = None;
        }
    }
}

#[async_trait]
impl ServerProcess for FakeProcess {
    fn id(&self) -> Option<u32> {
        Some(FAKE_PROCESS)
    }

    async fn wait(&mut self) -> ProcessExit {
        // Cleared as soon as it fires: `select!` may drop this future right
        // after, and polling a finished oneshot again panics.
        if let Some(crashed) = self.crashed.as_mut() {
            // Its result is the crash itself, already counted.
            crashed.await.ok();
            self.crashed = None;
        }
        self.shut().await;
        ProcessExit {
            status: self.exit.0.clone(),
            last_error_line: self.exit.1.clone(),
        }
    }

    async fn kill(&mut self) -> io::Result<()> {
        let (fails, gate) = if let Some((_, state)) = &self.server {
            let mut state = state.lock();
            state.kills += 1;
            (state.kill_fails, state.kill_gate.take())
        } else {
            (false, None)
        };
        if let Some(gate) = gate {
            // The test opens it, or drops its sender.
            gate.await.ok();
        }
        self.crashed = None;
        self.shut().await;
        if fails {
            return Err(io::Error::other("the process is gone"));
        }
        Ok(())
    }
}
