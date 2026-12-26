//! Errors of the storage layer.

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use jarvis_protocol::{ManifestError, PluginId};

use crate::database::error::{MigrationError, SqliteError};
use crate::logs::error::LoggerError;
use crate::secrets::error::SecretError;

/// What a `toml` error says went wrong, without a word of the file it read.
///
/// The message of [`StorageError::TomlRead`] names the kind of error, never
/// its text: a `permissions.toml` line can hold a path or an address, and
/// the message goes to the log. The whole error stays in the
/// variant's `details`, for the message box the user reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TomlErrorKind {
    /// The file is not valid TOML.
    Syntax,
    /// A key the type requires is missing.
    MissingField,
    /// The file holds a key the type does not know.
    UnknownField,
    /// A key's value does not have the type or the variant it needs.
    InvalidValue,
    /// A key appears twice.
    DuplicateKey,
}

impl TomlErrorKind {
    /// Reads `toml`'s message, which describes the kind of error; the
    /// message is never kept, since it can quote the file's text.
    fn of(message: &str) -> Self {
        let starts = |prefix: &str| message.starts_with(prefix);
        if starts("missing field") {
            Self::MissingField
        } else if starts("unknown field") {
            Self::UnknownField
        } else if starts("duplicate field") || starts("duplicate key") {
            Self::DuplicateKey
        } else if starts("invalid type")
            || starts("invalid value:")
            || starts("invalid length")
            || starts("invalid string")
            || starts("unknown variant")
        {
            Self::InvalidValue
        } else {
            Self::Syntax
        }
    }
}

impl fmt::Display for TomlErrorKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Syntax => "syntax error",
            Self::MissingField => "missing field",
            Self::UnknownField => "unknown field",
            Self::InvalidValue => "invalid value",
            Self::DuplicateKey => "duplicate key",
        })
    }
}

/// Where a TOML error starts, when `toml` gives a span for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TomlPlace {
    /// The line and column the error starts at, both 1-based.
    At {
        /// The line.
        line: usize,
        /// The column, counted in characters.
        column: usize,
    },
    /// `toml` gives no span: a missing field, say.
    Unknown,
}

impl fmt::Display for TomlPlace {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::At { line, column } => write!(formatter, " at line {line}, column {column}"),
            Self::Unknown => Ok(()),
        }
    }
}

/// Why a storage operation failed.
#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    /// The system reports no local application data folder.
    #[error("no local application data folder on this system")]
    NoDataDir,
    /// A file or folder could not be read, written or created.
    #[error("cannot access {}: {source}", .path.display())]
    Io {
        /// The file or folder.
        path: PathBuf,
        /// The underlying error.
        #[source]
        source: io::Error,
    },
    /// A TOML file does not match its type: syntax, missing or unknown field.
    ///
    /// The message names the file, the kind of error and its line and column,
    /// never the text of the line: a `permissions.toml` line can hold a path
    /// or an address, and this message goes to the log. The whole
    /// error, which quotes the line, stays in `details` for the message box
    /// the user reads.
    #[error("invalid {}: {kind}{place}", .path.display())]
    TomlRead {
        /// The file.
        path: PathBuf,
        /// What went wrong.
        kind: TomlErrorKind,
        /// Where it starts, when `toml` gives a span.
        place: TomlPlace,
        /// The whole error `toml` gave, whose `Display` quotes the faulty
        /// line: never logged, shown to the user so they can fix their file.
        /// Boxed, so a failed read does not make every `Result` of the crate
        /// as large as this one error.
        details: Box<toml::de::Error>,
    },
    /// An `ask` rule of `permissions.toml` on one value of a tool. The tool
    /// alone names it, never the value: this message goes to the log.
    #[error("invalid {}: rule for {tool}: an ask rule covers a whole tool", .path.display())]
    AskOnValue {
        /// The file.
        path: PathBuf,
        /// The rule's tool.
        tool: String,
    },
    /// A plugin manifest the protocol refuses.
    #[error("invalid {}: {source}", .path.display())]
    Manifest {
        /// The file.
        path: PathBuf,
        /// The underlying error. Boxed: it is far larger than the others.
        #[source]
        source: Box<ManifestError>,
    },
    /// A plugin's file or folder that resolves outside the plugin's folder.
    #[error("{} leads outside its plugin's folder", .0.display())]
    OutsidePlugin(PathBuf),
    /// Two plugin folders declare one id.
    #[error("more than one plugin declares the id {0}")]
    SharedPluginId(PluginId),
    /// A value could not be written as TOML.
    #[error("cannot write {} as TOML: {source}", .path.display())]
    TomlWrite {
        /// The file.
        path: PathBuf,
        /// The underlying error.
        #[source]
        source: toml::ser::Error,
    },
    /// The SQLite database failed.
    #[error("database error: {0}")]
    Sqlite(#[from] SqliteError),
    /// The database schema could not be brought up to date.
    #[error("database migration failed: {0}")]
    Migration(#[from] MigrationError),
    /// A turn stored as JSON could not be read or written.
    #[error("invalid stored turn: {0}")]
    Json(#[from] serde_json::Error),
    /// A timestamp does not fit in an SQLite integer.
    #[error("timestamp {0} is out of range")]
    Timestamp(u64),
    /// The system credential store failed or could not be reached.
    #[error("credential store error: {0}")]
    Secret(#[from] SecretError),
    /// The log files asked for cannot be written: fewer than two files
    /// kept, or a rotation size of zero.
    #[error("invalid log files: {0}")]
    LogFiles(&'static str),
    /// `RUST_LOG` holds a filter that cannot be read.
    #[error("invalid RUST_LOG: {0}")]
    LogLevel(String),
    /// Another logger already runs in this process.
    #[error("cannot install the logger: {0}")]
    Logger(#[from] LoggerError),
}

impl StorageError {
    /// [`StorageError::Io`] on `path`.
    pub(crate) fn io(path: &Path, source: io::Error) -> Self {
        Self::Io {
            path: path.to_path_buf(),
            source,
        }
    }

    /// The error of reading `path`, whose text is `text`, as `toml` gave it.
    ///
    /// The message names the file, the kind of error and its line and column,
    /// never a word of the file (see [`Self::TomlRead`]).
    pub(crate) fn toml_read(path: &Path, text: &str, details: toml::de::Error) -> Self {
        let place = details.span().map_or(TomlPlace::Unknown, |span| {
            let (line, column) = position(text, span.start);
            TomlPlace::At { line, column }
        });
        Self::TomlRead {
            path: path.to_path_buf(),
            kind: TomlErrorKind::of(details.message()),
            place,
            details: Box::new(details),
        }
    }

    /// The whole `toml` error, which quotes the faulty line: for the message
    /// box the user reads, never for a log.
    #[must_use]
    pub fn toml_details(&self) -> Option<&toml::de::Error> {
        match self {
            Self::TomlRead { details, .. } => Some(details.as_ref()),
            _ => None,
        }
    }
}

/// The 1-based line and character column of `offset` in `text`.
fn position(text: &str, offset: usize) -> (usize, usize) {
    let end = text.floor_char_boundary(offset.min(text.len()));
    let before = &text[..end];
    let line = before.bytes().filter(|&byte| byte == b'\n').count() + 1;
    let line_start = before.rfind('\n').map_or(0, |index| index + 1);
    let column = text[line_start..end].chars().count() + 1;
    (line, column)
}

/// Result of a storage operation.
pub type Result<T> = std::result::Result<T, StorageError>;

#[cfg(test)]
mod tests {
    use super::TomlErrorKind;

    #[test]
    fn reads_each_kind_of_toml_error() {
        // The prefixes `toml` and `serde` give their messages, one per kind.
        for (message, kind) in [
            ("missing field `validation`", TomlErrorKind::MissingField),
            (
                "unknown field `extra`, expected one of `revision`, `validation`",
                TomlErrorKind::UnknownField,
            ),
            ("duplicate field `a`", TomlErrorKind::DuplicateKey),
            (
                "duplicate key `a` in table `s`",
                TomlErrorKind::DuplicateKey,
            ),
            (
                "invalid type: string \"one\", expected u32",
                TomlErrorKind::InvalidValue,
            ),
            (
                "invalid value: integer `-1`, expected u32",
                TomlErrorKind::InvalidValue,
            ),
            (
                "unknown variant `sometimes`, expected one of `allow`, `deny`, `ask`",
                TomlErrorKind::InvalidValue,
            ),
            (
                "TOML parse error at line 1, column 3",
                TomlErrorKind::Syntax,
            ),
        ] {
            assert_eq!(TomlErrorKind::of(message), kind, "{message}");
        }
    }
}
