//! `drain`, the reader of a child's error output: it must keep the last
//! non-empty line without ever letting the memory grow, and must not stop at
//! a byte that is not UTF-8, at a read cut short, or at an error.

use std::collections::VecDeque;
use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};

use tokio::io::{AsyncRead, ReadBuf};

use crate::output::{MAX_LINE_BYTES, drain};

/// An [`AsyncRead`] giving a scripted sequence of results: some bytes, an
/// error, or the end when the script runs out.
struct Scripted {
    steps: VecDeque<io::Result<Vec<u8>>>,
}

impl Scripted {
    fn new(steps: Vec<io::Result<Vec<u8>>>) -> Self {
        Self {
            steps: steps.into(),
        }
    }
}

impl AsyncRead for Scripted {
    fn poll_read(
        mut self: Pin<&mut Self>,
        _wake: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        match self.steps.pop_front() {
            None => Poll::Ready(Ok(())),
            Some(Ok(bytes)) => {
                let taken = bytes.len().min(buffer.remaining());
                if taken < bytes.len() {
                    self.steps.push_front(Ok(bytes[taken..].to_vec()));
                }
                buffer.put_slice(&bytes[..taken]);
                Poll::Ready(Ok(()))
            }
            Some(Err(err)) => Poll::Ready(Err(err)),
        }
    }
}

#[tokio::test]
async fn no_output_keeps_no_line() {
    assert_eq!(drain(b"".as_slice(), None).await, None);
}

#[tokio::test]
async fn blank_lines_alone_keep_no_line() {
    assert_eq!(drain(b"\n\n\r\n \t\n".as_slice(), None).await, None);
}

#[tokio::test]
async fn a_single_line_without_a_newline_is_kept() {
    assert_eq!(
        drain(b"boom".as_slice(), None).await.as_deref(),
        Some("boom")
    );
}

#[tokio::test]
async fn the_last_message_wins() {
    assert_eq!(
        drain(b"first\nsecond\nthird\n".as_slice(), None)
            .await
            .as_deref(),
        Some("third")
    );
}

#[tokio::test]
async fn blank_lines_after_the_last_message_do_not_replace_it() {
    assert_eq!(
        drain(b"boom\n\n \r\n\t\n".as_slice(), None)
            .await
            .as_deref(),
        Some("boom")
    );
}

#[tokio::test]
async fn a_windows_line_end_is_not_part_of_the_line() {
    assert_eq!(
        drain(b"first\r\nboom\r\n \r\n\r\n".as_slice(), None)
            .await
            .as_deref(),
        Some("boom")
    );
}

#[tokio::test]
async fn a_carriage_return_inside_a_line_is_kept() {
    assert_eq!(
        drain(b"a\rb\n".as_slice(), None).await.as_deref(),
        Some("a\rb")
    );
}

#[tokio::test]
async fn whitespace_inside_a_message_is_kept() {
    assert_eq!(
        drain(b"  boom  \n".as_slice(), None).await.as_deref(),
        Some("  boom  ")
    );
}

#[tokio::test]
async fn a_line_of_only_whitespace_between_messages_is_skipped() {
    assert_eq!(
        drain(b"one\n \t \ntwo\n".as_slice(), None).await.as_deref(),
        Some("two")
    );
}

#[tokio::test]
async fn an_invalid_utf8_byte_does_not_stop_the_reading() {
    let mut output = vec![0xFF, b'\n'];
    output.extend(std::iter::repeat_n(b'x', 70 * 1024));
    output.push(b'\n');
    output.extend_from_slice(b"last \xFF line\n");
    let last = drain(output.as_slice(), None).await;
    assert_eq!(last.as_deref(), Some("last \u{FFFD} line"));
}

#[tokio::test]
async fn an_invalid_utf8_byte_is_replaced_in_the_line() {
    assert_eq!(
        drain(vec![b'x', 0xFF, b'y', b'\n'].as_slice(), None)
            .await
            .as_deref(),
        Some("x\u{FFFD}y")
    );
}

#[tokio::test]
async fn a_line_keeps_its_end_past_the_bound() {
    let mut output = vec![b'a'; 100 * 1024];
    output.extend_from_slice(b"TAIL\n");
    let last = drain(output.as_slice(), None)
        .await
        .expect("the line is the last one");
    assert_eq!(last.len(), MAX_LINE_BYTES);
    assert!(last.ends_with("TAIL"), "{last}");
}

#[tokio::test]
async fn a_line_of_the_bound_is_kept_whole() {
    let mut output = vec![b'a'; MAX_LINE_BYTES];
    output.push(b'\n');
    let last = drain(output.as_slice(), None)
        .await
        .expect("the line is the last one");
    assert_eq!(last.len(), MAX_LINE_BYTES);
}

#[tokio::test]
async fn a_line_one_byte_past_the_bound_loses_its_first_byte() {
    let mut output = vec![b'X'];
    output.extend(std::iter::repeat_n(b'a', MAX_LINE_BYTES));
    output.push(b'\n');
    let last = drain(output.as_slice(), None)
        .await
        .expect("the line is the last one");
    assert_eq!(last.len(), MAX_LINE_BYTES);
    assert!(!last.contains('X'), "{last}");
}

#[tokio::test]
async fn a_giant_line_without_a_newline_stays_bounded() {
    let output = vec![b'x'; 1024 * 1024];
    let last = drain(output.as_slice(), None).await;
    let last = last.expect("the giant line is the last one");
    assert_eq!(last.len(), MAX_LINE_BYTES);
    assert!(last.bytes().all(|byte| byte == b'x'));
}

#[tokio::test]
async fn an_interrupted_read_is_retried() {
    let reader = Scripted::new(vec![
        Err(io::Error::from(io::ErrorKind::Interrupted)),
        Ok(b"boom\n".to_vec()),
    ]);
    assert_eq!(drain(reader, None).await.as_deref(), Some("boom"));
}

#[tokio::test]
async fn a_read_error_keeps_the_partial_line_read_so_far() {
    let reader = Scripted::new(vec![Ok(b"boom".to_vec()), Err(io::Error::other("gone"))]);
    assert_eq!(drain(reader, None).await.as_deref(), Some("boom"));
}

#[tokio::test]
async fn a_read_error_after_a_complete_message_keeps_it() {
    let reader = Scripted::new(vec![Ok(b"boom\n".to_vec()), Err(io::Error::other("gone"))]);
    assert_eq!(drain(reader, None).await.as_deref(), Some("boom"));
}

#[tokio::test]
async fn a_read_error_with_nothing_read_keeps_no_line() {
    let reader = Scripted::new(vec![Err(io::Error::other("gone"))]);
    assert_eq!(drain(reader, None).await, None);
}

#[tokio::test]
async fn a_message_split_across_reads_is_joined() {
    let reader = Scripted::new(vec![Ok(b"bo".to_vec()), Ok(b"om\n".to_vec())]);
    assert_eq!(drain(reader, None).await.as_deref(), Some("boom"));
}

#[tokio::test]
async fn a_line_end_split_across_reads_still_ends_the_line() {
    let reader = Scripted::new(vec![Ok(b"boom\r".to_vec()), Ok(b"\nnext\n".to_vec())]);
    assert_eq!(drain(reader, None).await.as_deref(), Some("next"));
}

thread_local! {
    /// The lines `record` received on this thread.
    static REPORTED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn record(line: &str) {
    REPORTED.with(|lines| lines.borrow_mut().push(line.to_owned()));
}

#[tokio::test(flavor = "current_thread")]
async fn each_non_empty_line_is_reported_without_its_line_end() {
    let output = b"first\r\n\n \nsecond\nlast".as_slice();
    let kept = drain(output, Some(record)).await;
    let reported = REPORTED.with(std::cell::RefCell::take);
    assert_eq!(reported, ["first", "second", "last"]);
    assert_eq!(kept.as_deref(), Some("last"));
}
