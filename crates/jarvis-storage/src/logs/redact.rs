//! Cuts a panic's message out of a line before it reaches the file: tokio
//! puts it in the error of a task that panicked, which any line may carry,
//! and it may quote the user.

use std::io::{self, Write};

use serde_json::Value;

/// What tokio's `JoinError` writes before a panic's message, in its `Display`
/// then in its `Debug` (tokio 1.54, `runtime/task/error.rs`).
const MARKERS: [&str; 2] = ["panicked with message ", "JoinError::Panic("];

/// What takes the place of a marker's end of string.
const LEFT_OUT: &str = "[panic message left out]";

/// The line written for one that holds a marker and is not JSON.
const UNREADABLE: &[u8] = b"{\"level\":\"ERROR\",\"fields\":{\"message\":\"a log line with a panic message could not be read and was left out\"}}\n";

/// A writer of log lines that never passes a panic's message on. The writer
/// thread gives it each line whole.
pub(super) struct Redacted<W>(pub(super) W);

impl<W: Write> Write for Redacted<W> {
    fn write(&mut self, line: &[u8]) -> io::Result<usize> {
        match redacted(line) {
            Some(cut) => self.0.write_all(&cut)?,
            None => self.0.write_all(line)?,
        }
        Ok(line.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

/// The line to write in place of `line`, `None` when it holds no marker.
fn redacted(line: &[u8]) -> Option<Vec<u8>> {
    let text = String::from_utf8_lossy(line);
    if !MARKERS.iter().any(|marker| text.contains(marker)) {
        return None;
    }
    let Ok(mut value) = serde_json::from_slice::<Value>(line) else {
        return Some(UNREADABLE.to_vec());
    };
    cut(&mut value);
    let mut kept = value.to_string().into_bytes();
    kept.push(b'\n');
    Some(kept)
}

/// Cuts every string of `value` right after its first marker.
fn cut(value: &mut Value) {
    match value {
        Value::String(text) => {
            let end = MARKERS
                .iter()
                .filter_map(|marker| text.find(marker).map(|at| at + marker.len()))
                .min();
            if let Some(end) = end {
                text.truncate(end);
                text.push_str(LEFT_OUT);
            }
        }
        Value::Array(items) => items.iter_mut().for_each(cut),
        Value::Object(fields) => fields.values_mut().for_each(cut),
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}
