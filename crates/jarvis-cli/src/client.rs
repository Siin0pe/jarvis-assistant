//! The pipe client: the `hello` handshake, one [`PipeFrame`] per line, and
//! the state reload when the core's events have a gap.
//!
//! A [`Session`] speaks the protocol of
//! [`jarvis_protocol::PipeFrame`]: the client sends `hello`, the core
//! answers its own, then each `request` is answered by a `reply` with the
//! same id while the core publishes `event`s between them. A version
//! mismatch is refused on either side before any request.
//!
//! The bus keeps 1,024 events (ADR-0027). A CLI that falls behind sees a
//! gap in [`EventEnvelope::seq`](jarvis_protocol::EventEnvelope::seq); it
//! reads the core's state again (`status`) and goes on, as ADR-0027 asks
//! its clients to.

use std::collections::VecDeque;

use anyhow::{Context, Result, bail};
use futures::{SinkExt, StreamExt};
use jarvis_protocol::{
    Command, CommandOutcome, CoreStatus, EventEnvelope, Hello, PROTOCOL_VERSION, PipeFrame,
    check_version,
};
use tokio::io::{AsyncRead, AsyncWrite, ReadHalf, WriteHalf};
use tokio_util::codec::{FramedRead, FramedWrite, LinesCodec};

/// The longest line taken from the core: a frame is small (an event
/// carries a delta or a result), and a core that sends more is broken.
const MAX_FRAME_BYTES: usize = 1024 * 1024;

/// Events kept while a reply is awaited: the bus's own bound (ADR-0027),
/// so a core that publishes faster than it answers never grows the CLI
/// without end.
const PENDING_EVENTS: usize = 1_024;

/// The framed pipe, without the protocol's state.
pub(crate) struct Connection<S> {
    reader: FramedRead<ReadHalf<S>, LinesCodec>,
    writer: FramedWrite<WriteHalf<S>, LinesCodec>,
    next_id: u32,
    /// Events read while waiting for a reply, delivered before the socket.
    pending: VecDeque<EventEnvelope>,
    /// An event was dropped from `pending` because it was full.
    dropped_pending: bool,
}

impl<S> std::fmt::Debug for Connection<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Connection")
            .field("next_id", &self.next_id)
            .field("pending", &self.pending.len())
            .finish_non_exhaustive()
    }
}

impl<S> Connection<S>
where
    S: AsyncRead + AsyncWrite + Unpin + Send,
{
    fn new(stream: S) -> Self {
        let (read, write) = tokio::io::split(stream);
        Self {
            reader: FramedRead::new(read, LinesCodec::new_with_max_length(MAX_FRAME_BYTES)),
            writer: FramedWrite::new(write, LinesCodec::new_with_max_length(MAX_FRAME_BYTES)),
            next_id: 1,
            pending: VecDeque::new(),
            dropped_pending: false,
        }
    }

    async fn send(&mut self, frame: PipeFrame) -> Result<()> {
        let line = serde_json::to_string(&frame).context("a pipe frame cannot be serialized")?;
        self.writer
            .send(line)
            .await
            .context("the core's pipe is closed")
    }

    async fn next_frame(&mut self) -> Result<Option<PipeFrame>> {
        match self.reader.next().await {
            None => Ok(None),
            Some(Ok(line)) => serde_json::from_str(&line)
                .context("the core sent a line that is not a pipe frame")
                .map(Some),
            Some(Err(err)) => Err(err).context("the core's pipe cannot be read"),
        }
    }

    async fn request(&mut self, command: Command) -> Result<CommandOutcome> {
        let id = self.next_id;
        self.next_id = self
            .next_id
            .checked_add(1)
            .context("too many requests on one pipe")?;
        self.send(PipeFrame::Request { id, command }).await?;
        loop {
            match self.next_frame().await? {
                None => bail!("Jarvis closed the pipe before answering"),
                Some(PipeFrame::Reply {
                    id: answered,
                    outcome,
                }) if answered == id => return Ok(outcome),
                Some(PipeFrame::Reply {
                    id: 0,
                    outcome: CommandOutcome::Rejected { error },
                }) => return Err(error.into()),
                Some(PipeFrame::Reply { id: answered, .. }) => {
                    bail!("the core answered request {answered}, which the CLI did not send")
                }
                Some(PipeFrame::Event { envelope }) => self.keep(envelope),
                Some(PipeFrame::Hello { .. }) => bail!("the core sent its hello again"),
                Some(PipeFrame::Request { .. }) => bail!("the core sent a request"),
            }
        }
    }

    /// Keeps an event read while waiting for a reply. Past the bus's bound
    /// the oldest is dropped and the drop is remembered: the next event
    /// makes the client read the state again, as a lag of the bus would. A
    /// `seq` gap is another path to that reload, when the caller had already
    /// seen an earlier event; a drop before the first delivery leaves no gap
    /// to observe, hence the flag.
    fn keep(&mut self, envelope: EventEnvelope) {
        if self.pending.len() == PENDING_EVENTS {
            drop(self.pending.pop_front());
            self.dropped_pending = true;
        }
        self.pending.push_back(envelope);
    }

    /// Whether an event was dropped past [`PENDING_EVENTS`] since the last
    /// call.
    fn take_dropped(&mut self) -> bool {
        std::mem::take(&mut self.dropped_pending)
    }

    async fn next_event(&mut self) -> Result<Option<EventEnvelope>> {
        if let Some(envelope) = self.pending.pop_front() {
            return Ok(Some(envelope));
        }
        match self.next_frame().await? {
            None => Ok(None),
            Some(PipeFrame::Event { envelope }) => Ok(Some(envelope)),
            Some(PipeFrame::Reply { id, .. }) => {
                bail!("the core answered request {id}, which the CLI did not send")
            }
            Some(PipeFrame::Hello { .. }) => bail!("the core sent its hello again"),
            Some(PipeFrame::Request { .. }) => bail!("the core sent a request"),
        }
    }
}

/// A connection to the core, its `hello` exchanged and its version checked.
///
/// The commands of [`crate::commands`] drive it.
pub struct Session<S> {
    connection: Connection<S>,
    /// `seq` of the next event, once one has been seen.
    next_seq: Option<u64>,
    /// The state of the last `status`, served or read after a gap or a
    /// dropped event.
    status: Option<CoreStatus>,
}

impl<S> std::fmt::Debug for Session<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session")
            .field("connection", &self.connection)
            .field("next_seq", &self.next_seq)
            .field("status", &self.status.is_some())
            .finish_non_exhaustive()
    }
}

impl<S> Session<S>
where
    S: AsyncRead + AsyncWrite + Unpin + Send,
{
    /// Exchanges `hello` with the core on `stream`, and refuses another
    /// protocol version.
    ///
    /// # Errors
    ///
    /// When the core cannot be reached, closes the pipe during the
    /// handshake, sends something that is not a [`PipeFrame`], or speaks
    /// another [`PROTOCOL_VERSION`] (as `Reply` with id 0, or as its own
    /// `hello`).
    pub async fn open(stream: S) -> Result<Self> {
        let mut connection = Connection::new(stream);
        connection
            .send(PipeFrame::Hello {
                protocol_version: PROTOCOL_VERSION,
            })
            .await?;
        match connection.next_frame().await? {
            Some(PipeFrame::Hello { protocol_version }) => {
                check_version(Hello { protocol_version })?;
            }
            Some(PipeFrame::Reply {
                id: 0,
                outcome: CommandOutcome::Rejected { error },
            }) => return Err(error.into()),
            Some(PipeFrame::Reply { id, .. }) => {
                bail!("the core answered request {id} before any was sent")
            }
            Some(PipeFrame::Event { .. }) => bail!("the core sent an event before its hello"),
            Some(PipeFrame::Request { .. }) => bail!("the core sent a request before its hello"),
            None => bail!("Jarvis closed the pipe during the handshake"),
        }
        Ok(Self {
            connection,
            next_seq: None,
            status: None,
        })
    }

    /// The core's state as the last `status` read it, if one did.
    #[must_use]
    pub fn status(&self) -> Option<&CoreStatus> {
        self.status.as_ref()
    }

    pub(crate) async fn request(&mut self, command: Command) -> Result<CommandOutcome> {
        self.connection.request(command).await
    }

    /// The core's next event; `None` when the core closed the pipe.
    ///
    /// A gap in the events' `seq`, or an event dropped while a reply was
    /// awaited, reloads the state with `status` first, then the event is
    /// given as it came: the caller never sees a silent gap in the state,
    /// though the events themselves are lost (ADR-0027).
    pub(crate) async fn next_event(&mut self) -> Result<Option<EventEnvelope>> {
        let Some(envelope) = self.connection.next_event().await? else {
            return Ok(None);
        };
        let missed = self.observe(envelope.seq);
        let dropped = self.connection.take_dropped();
        if dropped || missed.is_some() {
            tracing::debug!(?missed, dropped, "the CLI fell behind the core's events");
            match self.request(Command::Status).await? {
                CommandOutcome::Status { core } => self.status = Some(*core),
                CommandOutcome::Rejected { error } => return Err(error.into()),
                CommandOutcome::Accepted
                | CommandOutcome::TurnStarted { .. }
                | CommandOutcome::ToolAnswered { .. }
                | CommandOutcome::Profiles { .. }
                | CommandOutcome::ProfileAdded { .. }
                | CommandOutcome::Plugins { .. }
                | CommandOutcome::Memory { .. }
                | CommandOutcome::Sessions { .. }
                | CommandOutcome::Session { .. }
                | CommandOutcome::Settings { .. }
                | CommandOutcome::AudioDevices { .. }
                | CommandOutcome::Voices { .. }
                | CommandOutcome::Onboarding { .. }
                | CommandOutcome::ModelsFolder { .. }
                | CommandOutcome::Connections { .. }
                | CommandOutcome::ConnectionCatalogue { .. }
                | CommandOutcome::Connection { .. }
                | CommandOutcome::ConnectionMetadata { .. }
                | CommandOutcome::ConnectionSearch { .. }
                | CommandOutcome::Accounts { .. }
                | CommandOutcome::PluginSettings { .. }
                | CommandOutcome::PermissionSettings { .. }
                | CommandOutcome::Shortcuts { .. }
                | CommandOutcome::Autostart { .. }
                | CommandOutcome::Screens { .. } => {
                    bail!("the core answered status with another command's answer")
                }
            }
        }
        Ok(Some(envelope))
    }

    /// Records `seq` and gives how many events were lost before it.
    fn observe(&mut self, seq: u64) -> Option<u64> {
        let missed = match self.next_seq {
            Some(expected) if seq > expected => Some(seq - expected),
            _ => None,
        };
        let next = seq.saturating_add(1);
        self.next_seq = Some(match self.next_seq {
            Some(expected) => expected.max(next),
            None => next,
        });
        missed
    }
}
