//! How a message names an address: a leaf the host of a connection and the
//! address of a person both read.

/// Whether `text` names `name` whole, in any case: « example.com » is
/// neither in « mcp.example.com » nor in « example.com.evil.net ».
pub(super) fn names_whole(text: &str, name: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    let text = text.to_lowercase();
    let part_of_name = |c: char| c.is_alphanumeric() || c == '-' || c == '_';
    text.match_indices(name).any(|(at, _)| {
        let starts = !text[..at]
            .chars()
            .next_back()
            .is_some_and(|c| part_of_name(c) || c == '.' || c == '@');
        let mut after = text[at + name.len()..].chars();
        let ends = match after.next() {
            // The end of a sentence, or one more label of another name.
            Some('.') => !after.next().is_some_and(part_of_name),
            Some(c) => !part_of_name(c),
            None => true,
        };
        starts && ends
    })
}

#[cfg(test)]
mod tests {
    use super::names_whole;

    #[test]
    fn a_host_is_named_whole_or_not_at_all() {
        let host = "mcp.example.com";
        for text in [
            "ajoute https://mcp.example.com/mcp",
            "Ajoute MCP.Example.com.",
            "mcp.example.com",
            "le serveur « mcp.example.com », merci",
        ] {
            assert!(names_whole(text, host), "{text}");
        }
        for text in [
            "ajoute l'interface example",
            "https://eu.mcp.example.com/",
            "https://mcp.example.com.evil.net/",
            "https://my-mcp.example.com/",
            "bot@mcp.example.com",
            "",
        ] {
            assert!(!names_whole(text, host), "{text}");
        }
        assert!(!names_whole("n'importe quoi", ""));
    }
}
