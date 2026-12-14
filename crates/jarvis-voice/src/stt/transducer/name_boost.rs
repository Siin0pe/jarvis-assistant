//! « Jarvis » as hotwords of sherpa-onnx's beam search: the name, outside
//! the model's vocabulary, written as the model's own pieces, so the
//! decoder favours it over a nearer word (« Travis », « J'arrive »)
//! (ADR-0094).
//!
//! sherpa-onnx 2.0.3 reads a hotword line that starts with `▁` and whose
//! pieces are all in `tokens.txt` as given, with no BPE model
//! (`EncodeHotwords`, `utils.cc`); a piece missing from the table would
//! send the line to the `modeling_unit` path, which splits it into
//! letters. So each spelling is kept only when the model's table holds
//! all its pieces, and a model without them gets no hotwords.

/// The spellings of « Jarvis » as Nemotron's pieces: capitalized, as the
/// model writes a name it punctuates, in its two splits of the end, and
/// in lower case. Without the model's BPE file the split it prefers is
/// not known, so each one is boosted.
const SPELLINGS: [&[&str]; 3] = [
    &["▁Ja", "r", "v", "is"],
    &["▁Ja", "r", "vi", "s"],
    &["▁j", "ar", "v", "is"],
];

/// The hotwords of the name for a model whose `tokens.txt` is `tokens`,
/// one spelling per line, or `None` when the table lacks a piece of
/// every spelling.
pub(super) fn hotwords(tokens: &str) -> Option<String> {
    let known: std::collections::HashSet<&str> = tokens
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .collect();
    let lines: Vec<String> = SPELLINGS
        .iter()
        .filter(|pieces| pieces.iter().all(|piece| known.contains(piece)))
        .map(|pieces| pieces.join(" "))
        .collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::hotwords;

    /// The lines of Nemotron's `tokens.txt` that hold the name's pieces,
    /// with their ids, among others.
    const NEMOTRON: &str =
        "<unk> 0\n▁ 2\ns 40\ni 47\nr 59\nv 141\n▁v 264\nvi 341\nar 422\nis 423\n▁Ja 604\n▁j 1021\n";

    #[test]
    fn each_spelling_whose_pieces_the_model_holds_is_a_hotword_line() {
        assert_eq!(
            hotwords(NEMOTRON).as_deref(),
            Some("▁Ja r v is\n▁Ja r vi s\n▁j ar v is")
        );
    }

    #[test]
    fn a_spelling_with_a_piece_the_model_lacks_is_left_out() {
        let without_vi = NEMOTRON.replace("vi 341\n", "");
        assert_eq!(
            hotwords(&without_vi).as_deref(),
            Some("▁Ja r v is\n▁j ar v is")
        );
    }

    #[test]
    fn a_model_without_the_pieces_gets_no_hotwords() {
        assert_eq!(hotwords("<unk> 0\n▁ 2\na 3\n"), None);
        assert_eq!(hotwords(""), None);
    }
}
