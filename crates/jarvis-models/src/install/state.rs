//! The terms and the result of an install: how long a download waits, and
//! what a call did.

use std::time::Duration;

/// How long a download waits before it fails (decided 2026-12-05,
/// JAR-82). There is no limit on the whole download: a large model may
/// take long. A download that times out is not tried again by itself: the
/// error names the file, and the next run resumes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Timeouts {
    /// To open the connection.
    pub connect: Duration,
    /// Without a single byte received, headers or body.
    pub idle: Duration,
}

impl Default for Timeouts {
    /// 30 s to connect, 60 s without a byte.
    fn default() -> Self {
        Self {
            connect: Duration::from_secs(30),
            idle: Duration::from_secs(60),
        }
    }
}

/// What [`Installer::install`](crate::Installer::install) did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Outcome {
    /// Every file was already there and checked: nothing was downloaded.
    AlreadyPresent,
    /// At least one file was downloaded.
    Installed,
    /// Stopped by the cancel token of
    /// [`Installer::install_watched`](crate::Installer::install_watched); the
    /// bytes received are kept, and the next install resumes them.
    Stopped,
}
