//! What to start and how its standard input and output are set: values, no effect.

use std::ffi::OsString;
use std::fmt;
use std::path::PathBuf;
use std::process::Stdio;

/// Which variables a child inherits from Jarvis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Environment {
    /// Every variable Jarvis has, plus [`Program::env`].
    Inherited,
    /// Only [`Program::env`]: nothing of Jarvis's environment leaks to a
    /// third-party MCP server.
    Explicit,
}

/// The program to start, with its arguments and environment.
///
/// Its [`Debug`](fmt::Debug) output hides the environment's values, which
/// may hold a key or a plugin's secret setting.
#[derive(Clone, PartialEq, Eq)]
pub struct Program {
    /// The executable.
    pub path: PathBuf,
    /// Its arguments.
    pub args: Vec<OsString>,
    /// Variables Jarvis gives the child, or adds to its environment when
    /// [`Program::environment`] is inherited.
    pub env: Vec<(OsString, OsString)>,
    /// Whether the child inherits Jarvis's environment.
    pub environment: Environment,
}

impl Program {
    /// `path` with no argument and no added variable, inheriting Jarvis's
    /// environment.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            args: Vec::new(),
            env: Vec::new(),
            environment: Environment::Inherited,
        }
    }
}

impl fmt::Debug for Program {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&OsString> = self.env.iter().map(|(name, _value)| name).collect();
        f.debug_struct("Program")
            .field("path", &self.path)
            .field("args", &self.args)
            .field("env", &names)
            .field("environment", &self.environment)
            .finish()
    }
}

/// What becomes of the standard input and output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pipes {
    /// No input, and the output goes nowhere: never read, never logged
    /// (`llama-server`, ADR-0013).
    Drained,
    /// Both are pipes the caller takes, with [`crate::Child::take_stdin`] and
    /// [`crate::Child::take_stdout`] (an MCP server on stdio).
    Stdio,
}

impl Pipes {
    /// The standard input's and output's setting.
    pub(crate) fn stdio(self) -> Stdio {
        match self {
            Self::Drained => Stdio::null(),
            Self::Stdio => Stdio::piped(),
        }
    }
}
