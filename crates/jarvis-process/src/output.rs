//! The error output of a child, read until it closes and kept as its last line.

use std::collections::VecDeque;
use std::io;

use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::task::JoinHandle;

/// The error output of a child.
pub(crate) enum ErrorOutput {
    /// Read by this task, whose result is its last line.
    Reading(JoinHandle<Option<String>>),
    /// Closed, with its last line.
    Read(Option<String>),
}

/// The most bytes of a line of the error output that are kept: past it, only
/// the line's end is kept. Far longer than a message for the user.
pub(crate) const MAX_LINE_BYTES: usize = 64 * 1024;

/// The most bytes read from the error output at once.
const READ_CHUNK_BYTES: usize = 8 * 1024;

/// What is done with each non-empty line of the error output, besides
/// keeping the last one: a function the caller gives, which decides alone
/// what it logs, since the output may hold user content.
pub type LineReport = fn(&str);

/// Reads an output of the process until it closes, so the pipe never fills
/// up and blocks the process, and returns its last non-empty line. This
/// module logs no line: each one goes to `report`, when there is one.
///
/// The output is read as bytes: a byte that is not UTF-8 (a Windows path in
/// the local code page) is not an error, and only the lines reported and the line kept are
/// decoded, lossily. At most [`MAX_LINE_BYTES`] of a line are kept, so a child that
/// never writes a newline cannot grow Jarvis's memory.
pub(crate) async fn drain(
    mut output: impl AsyncRead + Unpin,
    report: Option<LineReport>,
) -> Option<String> {
    let mut chunk = [0u8; READ_CHUNK_BYTES];
    let mut line = VecDeque::new();
    let mut line_has_content = false;
    let mut last: Option<VecDeque<u8>> = None;
    loop {
        let read = match output.read(&mut chunk).await {
            Ok(0) => break,
            Ok(read) => read,
            // A read cut short by a signal is not the end of the pipe.
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(err) => {
                tracing::debug!(error = %err, "reading a child's output stopped");
                break;
            }
        };
        for &byte in &chunk[..read] {
            if byte == b'\n' {
                end_line(&mut line, &mut line_has_content, &mut last, report);
                continue;
            }
            if !byte.is_ascii_whitespace() {
                line_has_content = true;
            }
            line.push_back(byte);
            if line.len() > MAX_LINE_BYTES {
                line.pop_front();
            }
        }
    }
    // A last line without its newline is still a line.
    end_line(&mut line, &mut line_has_content, &mut last, report);
    last.map(|mut line| String::from_utf8_lossy(line.make_contiguous()).into_owned())
}

/// Reads an output of the process until it closes and returns its first
/// `limit` bytes, decoded lossily. What comes past them is read and dropped,
/// so the pipe never fills up and blocks the process.
pub(crate) async fn read_start(
    mut output: impl AsyncRead + Unpin,
    limit: usize,
) -> io::Result<String> {
    // On the heap: the callers' futures would hold two of them.
    let mut chunk = vec![0u8; READ_CHUNK_BYTES];
    let mut kept = Vec::new();
    loop {
        let read = match output.read(&mut chunk).await {
            Ok(0) => return Ok(String::from_utf8_lossy(&kept).into_owned()),
            Ok(read) => read,
            // A read cut short by a signal is not the end of the pipe.
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(err) => return Err(err),
        };
        let room = limit.saturating_sub(kept.len()).min(read);
        kept.extend_from_slice(&chunk[..room]);
    }
}

/// Ends `line` at a newline: it goes to `report` and becomes the last line
/// kept when it holds anything but whitespace, and the reader moves on to
/// the next one.
fn end_line(
    line: &mut VecDeque<u8>,
    has_content: &mut bool,
    last: &mut Option<VecDeque<u8>>,
    report: Option<LineReport>,
) {
    // Windows ends a line with `\r\n`.
    if line.back() == Some(&b'\r') {
        line.pop_back();
    }
    if *has_content {
        if let Some(report) = report {
            report(&String::from_utf8_lossy(line.make_contiguous()));
        }
        *last = Some(std::mem::take(line));
    } else {
        line.clear();
    }
    *has_content = false;
}
