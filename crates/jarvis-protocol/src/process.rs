//! How a child process of Jarvis ended: `llama-server` (ADR-0242) or a
//! plugin's MCP server (ADR-0237).

use std::fmt;

/// How a process ended.
///
/// Its [`Debug`](fmt::Debug) hides the error line, so logging the whole value
/// cannot leak it.
#[derive(Clone, PartialEq, Eq)]
pub struct ProcessExit {
    /// The exit status, such as `exit status: 3`: safe to log.
    pub status: String,
    /// The last non-empty line of the error output, if any. It may hold user
    /// content (ADR-0242): it may be shown to the user (the model's `down`
    /// reason, a plugin's `failed` one), never logged.
    pub last_error_line: Option<String>,
}

impl fmt::Debug for ProcessExit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProcessExit")
            .field("status", &self.status)
            .field(
                "last_error_line",
                &self.last_error_line.as_ref().map(|_| "<hidden>"),
            )
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::ProcessExit;

    #[test]
    fn debug_hides_the_error_line() {
        let exit = ProcessExit {
            status: "exit status: 3".to_owned(),
            last_error_line: Some("the user's mail".to_owned()),
        };
        let shown = format!("{exit:?}");
        assert!(shown.contains("exit status: 3"), "{shown}");
        assert!(!shown.contains("mail"), "{shown}");
    }
}
