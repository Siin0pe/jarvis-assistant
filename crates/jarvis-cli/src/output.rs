//! What the CLI writes: an acknowledgement's line, and an error's one line
//! on stderr.

use std::io::Write as _;

/// The line `pause` prints.
pub(crate) const fn paused() -> &'static str {
    "paused\n"
}

/// The line `stop` prints.
pub(crate) const fn stopped() -> &'static str {
    "stopped\n"
}

/// The one line an error is reported on: its message, then its causes.
pub(crate) fn error(err: &anyhow::Error) -> String {
    format!("jarvis: {err:#}")
}

/// Writes `err` to stderr. A write that fails is logged, not returned: the
/// exit code already says that the command failed.
pub(crate) fn report(err: &anyhow::Error) {
    let mut stderr = std::io::stderr();
    if let Err(write) = writeln!(stderr, "{}", error(err)) {
        tracing::debug!(error = %write, "the error cannot be written");
    }
}

#[cfg(test)]
mod tests {
    use super::{error, paused, stopped};

    #[test]
    fn an_error_is_written_in_one_line_with_its_causes() {
        let err = anyhow::anyhow!("inner").context("outer");
        assert_eq!(error(&err), "jarvis: outer: inner");
    }

    #[test]
    fn an_acknowledgement_is_one_line() {
        assert_eq!(paused(), "paused\n");
        assert_eq!(stopped(), "stopped\n");
    }
}
