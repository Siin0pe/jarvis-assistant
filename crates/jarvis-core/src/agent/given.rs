//! The address of a connection comes from the user: a `connections.add`
//! whose host is in none of the user's messages is not run, so no card ever
//! offers a server the model made up (JAR-489). A made-up name may belong to
//! nobody today and to anyone tomorrow.
//!
//! A tool's result does not count: it may repeat what the model wrote, or
//! hold text from outside (ADR-0030).

use jarvis_protocol::{ChatMessage, ToolCall, ToolContent};

use crate::connections_tool::{self, Proposed};

/// What the model reads for an address the user did not give. It never
/// repeats the address.
const NOT_GIVEN: &str = "Not run: the user gave no such address, and one is never guessed. \
     Nothing was added. To link Gmail or Google Agenda, the user opens Fonctions and clicks \
     Lier; for another server, ask the user for its address.";

/// The calls of one answer, each with the model's id for it.
type Calls = Vec<(String, ToolCall)>;

/// Splits `calls` into those that may run and the answers to those that add
/// a connection whose address the user gave in none of `messages`.
pub(super) fn split(calls: Calls, messages: &[ChatMessage]) -> (Calls, Vec<ChatMessage>) {
    let (run, refused): (Calls, Calls) = calls
        .into_iter()
        .partition(|(_, call)| may_run(call, messages));
    let refused = refused
        .into_iter()
        .map(|(call_id, _)| ChatMessage::Tool {
            call_id,
            text: NOT_GIVEN.to_owned(),
        })
        .collect();
    (run, refused)
}

/// Whether `call` adds no connection, or one whose host the user wrote.
/// Arguments that cannot be read are the tool's to refuse.
fn may_run(call: &ToolCall, messages: &[ChatMessage]) -> bool {
    if !connections_tool::is_add(call) {
        return true;
    }
    let Ok(proposed) = Proposed::read(&call.arguments) else {
        return true;
    };
    let host = proposed.url.host();
    messages.iter().any(|message| match message {
        ChatMessage::User(parts) => parts.iter().any(|part| match part {
            ToolContent::Text { text } => names_host(text, &host),
            ToolContent::Image { .. } | ToolContent::ResourceLink { .. } => false,
        }),
        _ => false,
    })
}

/// Whether `text` names `host` whole, in any case: « example.com » is
/// neither in « mcp.example.com » nor in « example.com.evil.net ».
fn names_host(text: &str, host: &str) -> bool {
    if host.is_empty() {
        return false;
    }
    let text = text.to_lowercase();
    let part_of_name = |c: char| c.is_alphanumeric() || c == '-' || c == '_';
    text.match_indices(host).any(|(at, _)| {
        let starts = !text[..at]
            .chars()
            .next_back()
            .is_some_and(|c| part_of_name(c) || c == '.' || c == '@');
        let mut after = text[at + host.len()..].chars();
        let ends = match after.next() {
            // The end of a sentence, or one more label of another host.
            Some('.') => !after.next().is_some_and(part_of_name),
            Some(c) => !part_of_name(c),
            None => true,
        };
        starts && ends
    })
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{CORE_PLUGIN, ChatMessage, PluginId, ToolCall, ToolCallId, ToolContent};
    use serde_json::json;

    use super::{names_host, split};
    use crate::connections_tool::CONNECTIONS_ADD;

    fn add(url: &str) -> (String, ToolCall) {
        let call = ToolCall {
            id: ToolCallId::new("c1"),
            plugin_id: PluginId::new(CORE_PLUGIN),
            tool: CONNECTIONS_ADD.to_owned(),
            arguments: json!({ "url": url }),
            decision: None,
            summary: None,
            label: None,
        };
        ("m0".to_owned(), call)
    }

    fn user(text: &str) -> ChatMessage {
        ChatMessage::User(vec![ToolContent::Text {
            text: text.to_owned(),
        }])
    }

    #[test]
    fn an_address_the_model_made_up_or_read_in_a_tool_is_never_added() {
        let messages = [
            user("Peux-tu l'envoyer ?"),
            ChatMessage::Tool {
                call_id: "m1".to_owned(),
                text: "Results for https://mail-interface.example/".to_owned(),
            },
        ];
        let (run, refused) = split(vec![add("https://mail-interface.example/")], &messages);
        assert_eq!(run, []);
        let [ChatMessage::Tool { call_id, text }] = refused.as_slice() else {
            unreachable!("one answer to one call: {refused:?}");
        };
        assert_eq!(call_id, "m0");
        assert!(text.contains("clicks Lier"), "{text}");
        assert!(!text.contains("mail-interface"), "{text}");
    }

    #[test]
    fn an_address_the_user_gave_is_added() {
        let messages = [user("ajoute le serveur mcp.example.com")];
        let (run, refused) = split(vec![add("https://mcp.example.com/mcp")], &messages);
        assert_eq!(run.len(), 1);
        assert!(refused.is_empty(), "{refused:?}");
    }

    #[test]
    fn a_host_is_named_whole_or_not_at_all() {
        let host = "mcp.example.com";
        for text in [
            "ajoute https://mcp.example.com/mcp",
            "Ajoute MCP.Example.com.",
            "mcp.example.com",
            "le serveur « mcp.example.com », merci",
        ] {
            assert!(names_host(text, host), "{text}");
        }
        for text in [
            "ajoute l'interface example",
            "https://eu.mcp.example.com/",
            "https://mcp.example.com.evil.net/",
            "https://my-mcp.example.com/",
            "bot@mcp.example.com",
            "",
        ] {
            assert!(!names_host(text, host), "{text}");
        }
        assert!(!names_host("n'importe quoi", ""));
    }
}
