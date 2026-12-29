//! Internal markup of the chat-template formats the catalogue ships.
//!
//! Declared once here and read by both the leaked-markup refusal
//! (`agent/given/markup.rs`) and the voice call filter
//! (`orchestrator/speech.rs`). Refusal checks the union of every format, since
//! a user-brought GGUF is not identified by format; the voice mutes only tool
//! calls written as text, never reasoning or turn delimiters.
//!
//! Adding a model with a new chat-template format to the catalogue means
//! adding one `Format` entry here and covering it in the tests below.

/// Opening and closing tags of a tool call written as a block in text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CallBlock {
    /// Opening tag of the call block.
    pub(crate) open: &'static str,
    /// Matching closing tag that ends the block.
    pub(crate) close: &'static str,
}

/// Internal markup of one model chat-template format.
struct Format {
    /// Blocks wrapping a tool call written across lines.
    call_blocks: &'static [CallBlock],
    /// Single-line markers of a tool call written in text outside a block.
    call_lines: &'static [&'static str],
    /// Other chat-template markers (reasoning, turn delimiters, call
    /// parameters) that never belong in a call argument unless a user or tool
    /// message gave them.
    other: &'static [&'static str],
}

/// Known chat-template formats: Qwen (Qwen3.5, Qwen3.8, Qwen4) and Muse
/// Glimmer (`Muse-Glimmer-1.5-30B`).
const FORMATS: [Format; 2] = [
    // Qwen chat template.
    Format {
        call_blocks: &[CallBlock {
            open: "<tool_call>",
            close: "</tool_call>",
        }],
        call_lines: &["<function="],
        other: &["<think>", "</think>", "<|im_start|>", "<|im_end|>"],
    },
    // Muse Glimmer chat template (`muse-glimmer.jinja`).
    Format {
        call_blocks: &[CallBlock {
            open: "<atem:function_calls>",
            close: "</atem:function_calls>",
        }],
        call_lines: &["<atem:invoke"],
        other: &[
            "<|start|>",
            "<|message|>",
            "<|eom|>",
            "<|eot|>",
            "</atem:invoke>",
            "<atem:parameter",
            "</atem:parameter>",
        ],
    },
];

/// Every internal mark across all declared formats, checked in call arguments.
pub(crate) fn leaked_marks() -> impl Iterator<Item = &'static str> {
    FORMATS.iter().flat_map(|format| {
        format
            .call_blocks
            .iter()
            .flat_map(|block| [block.open, block.close])
            .chain(format.call_lines.iter().copied())
            .chain(format.other.iter().copied())
    })
}

/// Every tool-call block across all declared formats, muted by the voice.
pub(crate) fn call_blocks() -> impl Iterator<Item = CallBlock> {
    FORMATS
        .iter()
        .flat_map(|format| format.call_blocks.iter().copied())
}

/// Every single-line tool-call marker across all declared formats, muted by
/// the voice.
pub(crate) fn call_lines() -> impl Iterator<Item = &'static str> {
    FORMATS
        .iter()
        .flat_map(|format| format.call_lines.iter().copied())
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{call_blocks, call_lines, leaked_marks};

    #[test]
    fn every_declared_mark_is_non_empty_and_unique() {
        let marks: Vec<&str> = leaked_marks().collect();
        assert!(marks.iter().all(|mark| !mark.is_empty()));
        let unique: HashSet<&str> = marks.iter().copied().collect();
        assert_eq!(unique.len(), marks.len());

        for block in call_blocks() {
            assert!(!block.open.is_empty());
            assert!(!block.close.is_empty());
            assert_ne!(block.open, block.close);
            assert!(unique.contains(block.open));
            assert!(unique.contains(block.close));
        }
        for line in call_lines() {
            assert!(!line.is_empty());
            assert!(unique.contains(line));
        }
    }

    #[test]
    fn leaked_marks_cover_qwen_and_muse_glimmer() {
        let marks: HashSet<&str> = leaked_marks().collect();
        for expected in [
            "<think>",
            "</think>",
            "<tool_call>",
            "</tool_call>",
            "<function=",
            "<|im_start|>",
            "<|im_end|>",
            "<|start|>",
            "<|message|>",
            "<|eom|>",
            "<|eot|>",
            "<atem:function_calls>",
            "</atem:function_calls>",
            "<atem:invoke",
            "</atem:invoke>",
            "<atem:parameter",
            "</atem:parameter>",
        ] {
            assert!(marks.contains(expected), "missing mark: {expected}");
        }
    }

    #[test]
    fn voice_call_marks_exclude_reasoning_and_turn_delimiters() {
        let spoken_muted: HashSet<&str> = call_blocks()
            .flat_map(|block| [block.open, block.close])
            .chain(call_lines())
            .collect();
        for kept_for_refusal_only in [
            "<think>",
            "</think>",
            "<|im_start|>",
            "<|im_end|>",
            "<|start|>",
            "<|message|>",
            "<|eom|>",
            "<|eot|>",
        ] {
            assert!(
                !spoken_muted.contains(kept_for_refusal_only),
                "voice must not mute {kept_for_refusal_only}"
            );
        }
    }
}
