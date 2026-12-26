//! The address of a connection comes from the user: a `connections.add`
//! whose host is in none of the user's messages is not run, so no card ever
//! offers a server the model made up (JAR-489). A made-up name may belong to
//! nobody today and to anyone tomorrow.
//!
//! A tool's result does not count: it may repeat what the model wrote, or
//! hold text from outside (ADR-0030). Nor does the name of an attached file,
//! which came with the file.
//!
//! The address of a person, in a call to a connection, is not made up either:
//! the user gave it, or a tool found it (`people.rs`).
//!
//! The day of a reminder is the one the user said (`day.rs`), and so is the
//! unit of a delay (`unit.rs`) and its number (`number.rs`). A running timer
//! changes by the length they gave (`change.rs`).
//!
//! Nor does a call run whose text goes on with the model's own markup
//! (`markup.rs`).

mod change;
mod day;
mod markup;
mod named;
mod number;
mod people;
mod request;
mod unit;

use std::borrow::Cow;

use jarvis_protocol::{ChatMessage, ToolCall, ToolContent};

use super::prompt::is_attached_paths;
use crate::connections_tool::{self, Proposed};
use change::Moved;
use named::names_whole;

/// What the model reads for an address the user did not give. It never
/// repeats the address.
const NOT_GIVEN: &str = "Not run: the user gave no such address, and one is never guessed. \
     Nothing was added. For Gmail or Google Agenda, call connections.link when it is offered, \
     else the user opens Fonctions and clicks Lier; for another server, ask the user for its \
     address.";

/// What the model reads for a person's address nobody gave.
const NOBODY_GAVE: &str = "Not run: an e-mail address in the arguments was given by nobody, and one \
     is never guessed. Nothing was written or sent. Ask the user for the address, or find it \
     with a tool that reads their mails or events.";

/// What the model reads for a day the user did not say. It never repeats it.
const DAY_NOT_SAID: &str = "Not run: the user never said the day you wrote in daySaid. Nothing was \
     created or changed. Copy there the user's own words for the day, or leave it empty when they gave none: \
     \"at\" is then the next time that hour comes, today when it is still ahead; a change of an \
     existing reminder keeps its day in \"at\". Call the tool again now, without asking.";

/// What the model reads for a unit the user did not say. It never repeats it.
const UNIT_NOT_SAID: &str = "Not run: the user never said the unit you wrote in timeSaid. Nothing \
     was created or changed. If they gave one, copy their words exactly and call the tool again now. If they \
     gave a number alone, ask them whether it is minutes or hours, and create nothing until they \
     answer.";

/// What the model reads for a number the user did not say. It never repeats it.
const NUMBER_NOT_SAID: &str = "Not run: the user never said the number you wrote in timeSaid. \
     Nothing was created or changed. Copy the user's own words for the length, exactly, without working them \
     out, and call the tool again now. If they gave no length, ask them how long, and propose \
     none.";

/// What the model reads for a call whose text holds its own markup.
const MARKUP_LEAKED: &str = "Not run: a text of the arguments goes on with your own markup \
     (a think or tool_call tag). Nothing was done. Call the tool again with the text alone.";

/// The calls of one answer, each with the model's id for it.
type Calls = Vec<(String, ToolCall)>;

/// Splits `calls` into those that may run and the answers to those that hold
/// an address, a day, a unit or a number made up, or the model's own markup, as far as `messages` tell.
pub(super) fn split(calls: Calls, messages: &[ChatMessage]) -> (Calls, Vec<ChatMessage>) {
    let mut run = Calls::new();
    let mut refused = Vec::new();
    for (call_id, call) in calls {
        let repeated = change::is_repeated(&call, &run, messages);
        let told = repeated.then_some(Cow::Borrowed(ALREADY_DONE));
        match told.or_else(|| refusal(&call, messages)) {
            None => run.push((call_id, call)),
            Some(text) => refused.push(ChatMessage::Tool {
                call_id,
                text: text.into_owned(),
            }),
        }
    }
    (run, refused)
}

/// What the model reads for time added twice to one reminder in one turn.
const ALREADY_DONE: &str = "Not run: you already made this same change in this turn, and its \
     result is above. Do not add the time again: answer the user from that result.";

/// Why `call` may not run, for the model to read, if it holds what nobody gave.
fn refusal(call: &ToolCall, messages: &[ChatMessage]) -> Option<Cow<'static, str>> {
    let fixed = if adds_a_made_up_host(call, messages) {
        NOT_GIVEN
    } else if people::made_up(call, messages) {
        NOBODY_GAVE
    } else if day::made_up(call, messages) {
        DAY_NOT_SAID
    } else {
        let moved = change::moved(call, messages);
        let unchecked = moved != Moved::Right;
        if let Moved::Wrong(told) = moved {
            return Some(told);
        }
        if unchecked && unit::made_up(call, messages) {
            UNIT_NOT_SAID
        } else if unchecked && number::made_up(call, messages) {
            NUMBER_NOT_SAID
        } else if markup::leaked(call, messages) {
            MARKUP_LEAKED
        } else {
            return None;
        }
    };
    Some(Cow::Borrowed(fixed))
}

/// Whether `call` adds a connection whose host the user wrote nowhere.
/// Arguments that cannot be read are the tool's to refuse.
fn adds_a_made_up_host(call: &ToolCall, messages: &[ChatMessage]) -> bool {
    if !connections_tool::is_add(call) {
        return false;
    }
    let Ok(proposed) = Proposed::read(&call.arguments) else {
        return false;
    };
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
        AttachedFiles, CORE_PLUGIN, ChatMessage, PluginId, ToolCall, ToolCallId, ToolContent,
        UserInput,
    };
    use serde_json::json;

    use super::{DAY_NOT_SAID, split};
    use crate::agent::prompt::request_parts;
    use crate::connections_tool::CONNECTIONS_ADD;

    /// A day refused on a change must not move the reminder to today
    /// (JAR-636).
    #[test]
    fn a_day_refused_on_a_change_is_not_told_to_move_the_reminder() {
        let call = ToolCall {
            id: ToolCallId::new("c1"),
            plugin_id: PluginId::new("jarvis.reminders"),
            tool: "reminders.update".to_owned(),
            arguments: json!({ "id": "r1", "daySaid": "demain" }),
            decision: None,
            summary: None,
            label: None,
        };
        let asked = ChatMessage::User(vec![ToolContent::Text {
            text: "Décale-le à 19 heures.".to_owned(),
        }]);
        let (run, refused) = split(vec![("c1".to_owned(), call)], &[asked]);
        assert!(run.is_empty(), "{run:?}");
        assert!(matches!(
            refused.as_slice(),
            [ChatMessage::Tool { text, .. }] if text == DAY_NOT_SAID
        ));
        assert!(DAY_NOT_SAID.contains("keeps its day"));
    }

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
    fn a_mail_to_a_made_up_recipient_is_not_run_while_the_others_are() {
        let (_, mut draft) = add("");
        draft.plugin_id = PluginId::new("mcp:gmail");
        draft.tool = "create_draft".to_owned();
        draft.arguments = json!({ "to": ["test@example.com"] });
        let mut search = draft.clone();
        search.arguments = json!({ "query": "Paul" });
        let calls = vec![("m0".to_owned(), draft), ("m1".to_owned(), search)];
        let (run, refused) = split(calls, &[user("écris un mail de test")]);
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
        let messages = [ChatMessage::User(
            request_parts(&input, jarvis_protocol::Lang::Fr).unwrap(),
        )];
        assert!(format!("{messages:?}").contains(name));
        let (run, refused) = split(vec![add("https://mcp.example.com/mcp")], &messages);
        assert_eq!((run.len(), refused.len()), (0, 1));
    }

    /// « Recette 45 minutes.pdf » asks for no timer, « Réunion de demain.docx »
    /// for no day (JAR-526).
    #[test]
    fn a_time_in_the_name_of_an_attached_file_was_not_given() {
        for (text, name, arguments) in [
            (
                "Résume ce fichier et mets un minuteur",
                "Recette 45 minutes.pdf",
                json!({ "timeSaid": "45 minutes", "text": "Minuteur" }),
            ),
            (
                "Résume ce fichier et mets un minuteur de dix",
                "Lettre à Paul.docx",
                json!({ "timeSaid": "dix heures", "text": "Minuteur" }),
            ),
            (
                "Résume ce fichier et rappelle-moi à quinze heures d'appeler Alex",
                "Réunion de demain.docx",
                json!({ "timeSaid": "quinze heures", "daySaid": "demain", "text": "appeler Alex" }),
            ),
        ] {
            let mut call = add("").1;
            call.plugin_id = PluginId::new("jarvis.reminders");
            call.tool = "reminders.create".to_owned();
            call.arguments = arguments;
            let input = UserInput::Text {
                text: text.to_owned(),
                attachments: AttachedFiles::try_from(vec![format!("/home/me/{name}")]).ok(),
            };
            let asked =
                ChatMessage::User(request_parts(&input, jarvis_protocol::Lang::Fr).unwrap());
            let (run, refused) = split(vec![("c1".to_owned(), call)], &[asked]);
            assert_eq!((run.len(), refused.len()), (0, 1), "{name}");
        }
    }

    #[test]
    fn an_address_the_user_gave_is_added() {
        let messages = [user("ajoute le serveur mcp.example.com")];
        let (run, refused) = split(vec![add("https://mcp.example.com/mcp")], &messages);
        assert_eq!(run.len(), 1);
        assert!(refused.is_empty(), "{refused:?}");
    }
}
