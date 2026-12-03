//! Server-sent events: turns the bytes of a response body into the `data`
//! payloads of its events.
//!
//! Only `data:` lines matter for a chat completion stream: comment lines
//! (`:`, llama-server's pings) and other fields (`event:`, `id:`) are skipped
//! ([SSE standard](https://html.spec.whatwg.org/multipage/server-sent-events.html)).

/// Splits a byte stream into the `data` payloads it carries.
///
/// Bytes arrive in arbitrary chunks: a line, or a UTF-8 character, may be
/// cut in two. Lines are only decoded once complete.
#[derive(Debug, Default)]
pub(super) struct SseDecoder {
    pending: Vec<u8>,
}

impl SseDecoder {
    /// Feeds bytes and returns the payloads of the `data:` lines they
    /// complete, in order.
    pub(super) fn feed(&mut self, bytes: &[u8]) -> Result<Vec<String>, std::str::Utf8Error> {
        self.pending.extend_from_slice(bytes);
        let mut payloads = Vec::new();
        while let Some(end) = self.pending.iter().position(|&byte| byte == b'\n') {
            let line: Vec<u8> = self.pending.drain(..=end).collect();
            let line = std::str::from_utf8(&line)?.trim_end_matches(['\n', '\r']);
            if let Some(data) = line.strip_prefix("data:") {
                payloads.push(data.strip_prefix(' ').unwrap_or(data).to_owned());
            }
        }
        Ok(payloads)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_data_lines() {
        let mut decoder = SseDecoder::default();
        let payloads = decoder
            .feed(b": ping\nevent: message\ndata: {\"a\":1}\nid: 7\n\ndata:[DONE]\n")
            .unwrap();
        assert_eq!(payloads, ["{\"a\":1}", "[DONE]"]);
    }

    #[test]
    fn joins_lines_cut_across_chunks() {
        let mut decoder = SseDecoder::default();
        assert_eq!(
            decoder.feed(b"data: {\"text\":\"pa").unwrap(),
            Vec::<String>::new()
        );
        assert_eq!(
            decoder.feed(b"ris\"}\r\n").unwrap(),
            ["{\"text\":\"paris\"}"]
        );
    }

    #[test]
    fn joins_a_character_cut_across_chunks() {
        let mut decoder = SseDecoder::default();
        let line = "data: é\n".as_bytes();
        // "é" is two bytes in UTF-8: cut between them.
        let cut = line.iter().position(|&byte| byte >= 0x80).unwrap() + 1;
        assert_eq!(decoder.feed(&line[..cut]).unwrap(), Vec::<String>::new());
        assert_eq!(decoder.feed(&line[cut..]).unwrap(), ["é"]);
    }

    #[test]
    fn refuses_invalid_utf8() {
        let mut decoder = SseDecoder::default();
        assert!(decoder.feed(b"data: \xff\n").is_err());
    }
}
