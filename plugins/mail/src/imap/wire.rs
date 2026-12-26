//! IMAP on a byte stream: tagged commands written, responses read one at a
//! time and parsed by `imap-proto` (RFC 3501, section 2.2). Generic over
//! the stream, so tests drive it over an in-memory pipe.

use std::io;

use imap_proto::{Response, Status};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use crate::error::MailError;

/// Bytes asked of the stream per read.
const READ_CHUNK: usize = 64 * 1024;

/// The longest response held: a mail read up to [`super::MAIL_BYTES`],
/// with its flags and headers, fits four times over.
const RESPONSE_MAX: usize = 1024 * 1024;

/// The most the responses of one command hold together: the largest fetch, a
/// thread's 20 mails of [`super::MAIL_BYTES`], twice over.
const COMMAND_MAX: usize = 10 * 1024 * 1024;

/// One IMAP connection.
pub(super) struct Wire<S> {
    stream: S,
    buffer: Vec<u8>,
    tag: u32,
}

impl<S: AsyncRead + AsyncWrite + Unpin + Send> Wire<S> {
    /// Reads the server's greeting.
    ///
    /// # Errors
    ///
    /// [`MailError::Protocol`] when the server greets with `BYE` or
    /// something else than `OK` or `PREAUTH`; [`MailError::Link`] when the
    /// connection breaks.
    pub(super) async fn greet(stream: S) -> Result<Self, MailError> {
        let mut wire = Self {
            stream,
            buffer: Vec::with_capacity(READ_CHUNK),
            tag: 0,
        };
        match wire.read().await? {
            Response::Data {
                status: Status::Ok | Status::PreAuth,
                ..
            } => Ok(wire),
            _ => Err(MailError::Protocol),
        }
    }

    /// Runs `command` and gives back the responses before its completion.
    ///
    /// # Errors
    ///
    /// [`MailError::Refused`] naming `action` when the server answers `NO`
    /// or `BAD`; [`MailError::Link`] or [`MailError::Protocol`] otherwise.
    pub(super) async fn run(
        &mut self,
        command: &str,
        action: &'static str,
    ) -> Result<Vec<Response<'static>>, MailError> {
        let tag = self.send(command).await?;
        let mut data = Vec::new();
        let mut held = 0;
        loop {
            let (size, response) = self.read_sized().await?;
            held += size;
            if held > COMMAND_MAX {
                return Err(MailError::Protocol);
            }
            match response {
                Response::Done {
                    tag: done, status, ..
                } if done.0 == tag => {
                    return match status {
                        Status::Ok => Ok(data),
                        _ => Err(MailError::Refused { action }),
                    };
                }
                Response::Data {
                    status: Status::Bye,
                    ..
                } => return Err(closed()),
                other => data.push(other),
            }
        }
    }

    /// Runs `command`, answering each continuation request with `answer`
    /// (a SASL exchange, RFC 3501 section 6.2.2).
    ///
    /// # Errors
    ///
    /// [`MailError::Login`] when the server refuses it.
    pub(super) async fn authenticate(
        &mut self,
        command: &str,
        answer: &str,
    ) -> Result<(), MailError> {
        let tag = self.send(command).await?;
        loop {
            match self.read().await? {
                Response::Continue(_) => {
                    self.write(&format!("{answer}\r\n")).await?;
                }
                Response::Done {
                    tag: done, status, ..
                } if done.0 == tag => {
                    return match status {
                        Status::Ok => Ok(()),
                        _ => Err(MailError::Login),
                    };
                }
                Response::Data {
                    status: Status::Bye,
                    ..
                } => return Err(closed()),
                _ => {}
            }
        }
    }

    /// Writes `command` under a new tag, and gives back the tag.
    async fn send(&mut self, command: &str) -> Result<String, MailError> {
        self.tag += 1;
        let tag = format!("J{}", self.tag);
        self.write(&format!("{tag} {command}\r\n")).await?;
        Ok(tag)
    }

    async fn write(&mut self, line: &str) -> Result<(), MailError> {
        self.stream
            .write_all(line.as_bytes())
            .await
            .map_err(MailError::Link)?;
        self.stream.flush().await.map_err(MailError::Link)
    }

    /// The next response; an untagged line this build cannot parse is
    /// skipped, as RFC 3501 section 7 lets a client ignore unknown data.
    async fn read(&mut self) -> Result<Response<'static>, MailError> {
        self.read_sized().await.map(|(_, response)| response)
    }

    /// The next response, and the bytes it took.
    async fn read_sized(&mut self) -> Result<(usize, Response<'static>), MailError> {
        loop {
            if !self.buffer.is_empty() {
                let parsed = match Response::parse(&self.buffer) {
                    Ok((rest, response)) => {
                        Some(Ok((self.buffer.len() - rest.len(), response.into_owned())))
                    }
                    Err(nom::Err::Incomplete(_)) => None,
                    Err(nom::Err::Error(_) | nom::Err::Failure(_)) => Some(Err(())),
                };
                match parsed {
                    Some(Ok((used, response))) => {
                        self.buffer.drain(..used);
                        return Ok((used, response));
                    }
                    Some(Err(())) if self.skip_untagged() => continue,
                    Some(Err(())) => return Err(MailError::Protocol),
                    None => {}
                }
            }
            if self.buffer.len() > RESPONSE_MAX {
                return Err(MailError::Protocol);
            }
            self.buffer.reserve(READ_CHUNK);
            let read = self
                .stream
                .read_buf(&mut self.buffer)
                .await
                .map_err(MailError::Link)?;
            if read == 0 {
                return Err(MailError::Link(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "the server closed the connection",
                )));
            }
        }
    }

    /// Drops a whole untagged line with no literal; `false` when the buffer
    /// does not start with one.
    fn skip_untagged(&mut self) -> bool {
        if !self.buffer.starts_with(b"* ") {
            return false;
        }
        let Some(end) = self.buffer.windows(2).position(|pair| pair == b"\r\n") else {
            return false;
        };
        if self.buffer[..end].ends_with(b"}") {
            return false;
        }
        self.buffer.drain(..end + 2);
        true
    }
}

fn closed() -> MailError {
    MailError::Link(io::Error::new(
        io::ErrorKind::ConnectionAborted,
        "the server ended the session",
    ))
}
