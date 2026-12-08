//! What both systems' transports share: the variable that moves the
//! endpoint and the stream the client speaks over. A leaf of `transport`,
//! imported by its siblings, so no module imports its parent (AGENTS.md,
//! « Module layout »).

use tokio::io::{AsyncRead, AsyncWrite};

/// Environment variable that moves the endpoint of the core's pipe.
pub const PIPE_ENV: &str = "JARVIS_PIPE";

/// The stream to the core's pipe, read and written by a [`Session`].
///
/// [`Session`]: crate::Session
pub trait Transport: AsyncRead + AsyncWrite + Unpin + Send {}

impl<T> Transport for T where T: AsyncRead + AsyncWrite + Unpin + Send {}
