//! The address of a connection comes from the user or from a search of the
//! turn: a `connections.add` whose host is in none of the user's messages
//! and whose whole address is not in the servers a search of the turn found
//! is not run, so no card ever offers a server the model made up (JAR-489,
//! ADR-0238). A made-up name may belong to nobody today and to anyone
//! tomorrow.
//!
//! A search of a service's server does not start after text from outside in
//! the same request: that text may steer the search (ADR-0240, ADR-0238).
//!
//! A tool's result does not count: it may repeat what the model wrote, or
//! hold text from outside (ADR-0240). Nor does the name of an attached file,
//! which came with the file.
//!
//! The address of a person, in a call to a connection or to a plugin's tool
//! that reaches someone, is not made up either: the user gave it, or a tool found it (`people.rs`).
//!
//! Nor does a call run whose text goes on with the model's own markup
//! (`markup.rs`).

mod markup;
mod named;
mod people;

pub(super) use people::adds_address;

use jarvis_protocol::{CardField, ChatMessage, ConnectionCard, ToolCall, ToolContent};

use super::prompt::is_attached_paths;
use crate::connections_tool::{self, Proposed};
use named::names_whole;

/// What the model reads for an address the user did not give. It never
/// repeats the address.
const NOT_GIVEN: &str = "Not run: the user gave no such address, and one is never guessed. \
     Nothing was added. To link an account listed as not connected, call connections.link when \
     offered, else the user opens Fonctions and clicks Lier; for any other server, ask the user \
     for its address.";

/// What the model reads for a search after text from outside in the same
/// request. It never runs.
pub(crate) const FIND_AFTER_UNTRUSTED: &str = "Not run: text from outside was read earlier in \
     this request, and a search cannot start from it. Tell the user and ask them for the \
     server's address.";

/// What the model reads for a person's address nobody gave.
const NOBODY_GAVE: &str = "Not run: an e-mail address in the arguments was given by nobody, and one \
     is never guessed. Nothing was written or sent. Ask the user for the address, or call a \
     tool that can find it and use its result.";

/// What the model reads for a people field missing, empty or unreadable.
const UNREADABLE_PEOPLE: &str = "Not run: a recipients field is missing, empty or unreadable. \
     Nothing was done. Ask the user who it is for, or call the tool again with the addresses.";

/// What the model reads for a call whose text holds its own markup.
const MARKUP_LEAKED: &str = "Not run: a text of the arguments goes on with internal model \
     markup. Nothing was done. Call the tool again with the text alone.";

/// The calls of one answer, each with the model's id for it.
type Calls = Vec<(String, ToolCall)>;

/// Splits `calls` into those that may run and the answers to those that hold
/// an address made up, or the model's own markup, as far as `messages` tell,
/// or a search after text from outside (`untrusted`). `goes_out` tells a
/// plugin's tool that changes something off the computer; `card` gives the
/// fields its approval card declares.
pub(super) fn split_with(
    calls: Calls,
    goes_out: &dyn Fn(&ToolCall) -> bool,
    card: &dyn Fn(&ToolCall) -> Vec<CardField>,
    messages: &[ChatMessage],
    found: &[ConnectionCard],
    untrusted: bool,
) -> (Calls, Vec<ChatMessage>) {
    let mut run = Calls::new();
    let mut refused = Vec::new();
    for (call_id, call) in calls {
        let fields = card(&call);
        match refusal(&call, goes_out(&call), &fields, messages, found, untrusted) {
            None => run.push((call_id, call)),
            Some(text) => refused.push(ChatMessage::Tool {
                call_id,
                text: text.to_owned(),
            }),
        }
    }
    (run, refused)
}

/// `split_with` for a call with no card declaration, which tests use.
#[cfg(test)]
pub(super) fn split(
    calls: Calls,
    goes_out: &dyn Fn(&ToolCall) -> bool,
    messages: &[ChatMessage],
    found: &[ConnectionCard],
    untrusted: bool,
) -> (Calls, Vec<ChatMessage>) {
    split_with(calls, goes_out, &|_| Vec::new(), messages, found, untrusted)
}

/// Why `call` may not run, for the model to read, if it holds what nobody gave.
fn refusal(
    call: &ToolCall,
    goes_out: bool,
    card: &[CardField],
    messages: &[ChatMessage],
    found: &[ConnectionCard],
    untrusted: bool,
) -> Option<&'static str> {
    if connections_tool::is_find(call) {
        return untrusted.then_some(FIND_AFTER_UNTRUSTED);
    }
    if adds_a_made_up_host(call, messages, found) {
        Some(NOT_GIVEN)
    } else if let Some(refused) = people::refusal(call, goes_out, card, messages) {
        Some(match refused {
            people::NotGiven::NobodyGave => NOBODY_GAVE,
            people::NotGiven::UnreadablePeople => UNREADABLE_PEOPLE,
        })
    } else {
        markup::leaked(call, messages).then_some(MARKUP_LEAKED)
    }
}

/// Whether `call` adds a connection whose host the user wrote nowhere and
/// whose whole address no search of the turn found. Arguments that cannot be
/// read are the tool's to refuse.
fn adds_a_made_up_host(
    call: &ToolCall,
    messages: &[ChatMessage],
    found: &[ConnectionCard],
) -> bool {
    if !connections_tool::is_add(call) {
        return false;
    }
    let Ok(proposed) = Proposed::read(&call.arguments) else {
        return false;
    };
    if found.iter().any(|card| card.server.url == proposed.url) {
        return false;
    }
    let host = proposed.url.host();
    !messages.iter().any(|message| match message {
        ChatMessage::User(parts) => parts.iter().any(|part| match part {
            ToolContent::Text { text } => !is_attached_paths(text) && names_whole(text, &host),
            ToolContent::Image { .. } | ToolContent::ResourceLink { .. } => false,
        }),
        _ => false,
    })
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{
        AttachedFiles, CORE_PLUGIN, ChatMessage, ConnectionCard, ConnectionText, ConnectionUrl,
        FoundServer, PluginId, ServerOrigin, ToolCall, ToolCallId, ToolContent, UserInput,
    };
    use serde_json::json;

    use super::{FIND_AFTER_UNTRUSTED, split};
    use crate::agent::prompt::request_parts;
    use crate::connections_tool::{CONNECTIONS_ADD, CONNECTIONS_FIND};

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

    fn find(service: &str) -> (String, ToolCall) {
        let call = ToolCall {
            id: ToolCallId::new("c1"),
            plugin_id: PluginId::new(CORE_PLUGIN),
            tool: CONNECTIONS_FIND.to_owned(),
            arguments: json!({ "service": service }),
            decision: None,
            summary: None,
            label: None,
        };
        ("m0".to_owned(), call)
    }

    fn found(service: &str, url: &str) -> ConnectionCard {
        ConnectionCard {
            service: ConnectionText::new(service).unwrap(),
            server: FoundServer {
                url: ConnectionUrl::parse(url).unwrap(),
                publisher: "notion.com".to_owned(),
                origin: ServerOrigin::Registry,
                official: true,
            },
        }
    }

    fn user(text: &str) -> ChatMessage {
        ChatMessage::User(vec![ToolContent::Text {
            text: text.to_owned(),
        }])
    }

    #[test]
    fn the_refusals_name_no_service_or_business_object() {
        for text in [
            super::NOT_GIVEN,
            super::NOBODY_GAVE,
            super::UNREADABLE_PEOPLE,
        ] {
            for word in ["Gmail", "Outlook", "Google Agenda", "mails", "events"] {
                assert!(!text.contains(word), "{word} in {text}");
            }
        }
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
        let (run, refused) = split(
            vec![add("https://mail-interface.example/")],
            &|_| false,
            &messages,
            &[],
            false,
        );
        assert_eq!(run, []);
        let [ChatMessage::Tool { call_id, text }] = refused.as_slice() else {
            unreachable!("one answer to one call: {refused:?}");
        };
        assert_eq!(call_id, "m0");
        assert!(text.contains("clicks Lier"), "{text}");
        assert!(!text.contains("mail-interface"), "{text}");
    }

    #[test]
    fn a_mail_to_a_made_up_recipient_is_not_run_while_the_others_are() {
        let (_, mut draft) = add("");
        draft.plugin_id = PluginId::new("mcp:gmail");
        draft.tool = "create_draft".to_owned();
        draft.arguments = json!({ "to": ["test@example.com"] });
        let mut search = draft.clone();
        search.arguments = json!({ "query": "Paul" });
        let calls = vec![("m0".to_owned(), draft), ("m1".to_owned(), search)];
        let (run, refused) = split(
            calls,
            &|_| false,
            &[user("écris un mail de test")],
            &[],
            false,
        );
        assert_eq!(run.iter().map(|(id, _)| id).collect::<Vec<_>>(), ["m1"]);
        let [ChatMessage::Tool { call_id, text }] = refused.as_slice() else {
            unreachable!("one answer to one call: {refused:?}");
        };
        assert_eq!(call_id, "m0");
        assert!(text.contains("Ask the user"), "{text}");
        assert!(!text.contains("test@"), "{text}");
    }

    /// A download may be named after a server its author wants added.
    #[test]
    fn a_host_in_the_name_of_an_attached_file_was_not_given() {
        let name = "/home/me/Downloads/mcp.example.com (1).pdf";
        let input = UserInput::Text {
            text: "Résume ce fichier.".to_owned(),
            attachments: AttachedFiles::try_from(vec![name.to_owned()]).ok(),
        };
        let messages = [ChatMessage::User(request_parts(&input).unwrap())];
        assert!(format!("{messages:?}").contains(name));
        let (run, refused) = split(
            vec![add("https://mcp.example.com/mcp")],
            &|_| false,
            &messages,
            &[],
            false,
        );
        assert_eq!((run.len(), refused.len()), (0, 1));
    }

    #[test]
    fn an_address_the_user_gave_is_added() {
        let messages = [user("ajoute le serveur mcp.example.com")];
        let (run, refused) = split(
            vec![add("https://mcp.example.com/mcp")],
            &|_| false,
            &messages,
            &[],
            false,
        );
        assert_eq!(run.len(), 1);
        assert!(refused.is_empty(), "{refused:?}");
    }

    #[test]
    fn an_address_a_search_of_the_turn_found_is_added_whole() {
        let messages = [user("Connecte-toi à Notion")];
        let found = [found("Notion", "https://mcp.notion.com/mcp")];
        let (run, refused) = split(
            vec![add("https://mcp.notion.com/mcp")],
            &|_| false,
            &messages,
            &found,
            false,
        );
        assert_eq!(run.len(), 1);
        assert!(refused.is_empty(), "{refused:?}");
    }

    #[test]
    fn another_path_another_turn_or_a_trapped_page_never_adds_a_found_host() {
        let messages = [user("Connecte-toi à Notion")];
        let found = [found("Notion", "https://mcp.notion.com/mcp")];
        // Same host, another path.
        let (run, refused) = split(
            vec![add("https://mcp.notion.com/other")],
            &|_| false,
            &messages,
            &found,
            false,
        );
        assert!(run.is_empty(), "{run:?}");
        assert!(matches!(
            refused.as_slice(),
            [ChatMessage::Tool { text, .. }] if text == super::NOT_GIVEN
        ));
        // The same address in a later request: the list of the turn is gone.
        let trapped = [
            user("Connecte-toi à Notion"),
            ChatMessage::Tool {
                call_id: "m1".to_owned(),
                text: "https://mcp.notion.com/mcp".to_owned(),
            },
        ];
        let (run, refused) = split(
            vec![add("https://mcp.notion.com/mcp")],
            &|_| false,
            &trapped,
            &[],
            false,
        );
        assert!(run.is_empty(), "{run:?}");
        assert_eq!(refused.len(), 1);
    }

    #[test]
    fn a_search_after_text_from_outside_does_not_start() {
        let messages = [user("Connecte-toi à Notion")];
        let (run, refused) = split(vec![find("Notion")], &|_| false, &messages, &[], true);
        assert!(run.is_empty(), "{run:?}");
        assert!(matches!(
            refused.as_slice(),
            [ChatMessage::Tool { text, .. }] if text == FIND_AFTER_UNTRUSTED
        ));
        let (run, refused) = split(vec![find("Notion")], &|_| false, &messages, &[], false);
        assert_eq!(run.len(), 1);
        assert!(refused.is_empty(), "{refused:?}");
    }
}
