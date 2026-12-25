//! The day of a reminder comes from the user: a tool that takes their own
//! words for it (`daySaid`) is not run with a « demain » they never said. Asked
//! « rappelle-moi à quinze heures » in the morning, the model wrote
//! « demain » there and gave the next day's date (JAR-526).

use jarvis_protocol::{ChatMessage, ToolCall};

use super::request;

/// The argument that holds the user's own words for the day.
const DAY_SAID: &str = "daySaid";

/// The next day, in French and in English, typed in haste too: the day the
/// model makes up. Any other word passes: the user may have said it another
/// way (« le quinze », « le 15 »).
const NEXT_DAY: &[&str] = &["demain", "lendemain", "demin", "tomorrow", "tmrw"];

/// Whether `call` says « tomorrow » for a request that does not.
pub(super) fn made_up(call: &ToolCall, messages: &[ChatMessage]) -> bool {
    call.arguments
        .get(DAY_SAID)
        .and_then(|day| day.as_str())
        .is_some_and(names_next_day)
        && !request::says(messages, names_next_day, names_next_day)
}

/// Whether `text` names the next day.
fn names_next_day(text: &str) -> bool {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| NEXT_DAY.contains(&word))
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{ChatMessage, PluginId, ToolCall, ToolCallId, ToolContent};
    use serde_json::{Value, json};

    use super::made_up;

    fn create(arguments: Value) -> ToolCall {
        ToolCall {
            id: ToolCallId::new("c1"),
            plugin_id: PluginId::new("jarvis.reminders"),
            tool: "reminders.create".to_owned(),
            arguments,
            decision: None,
            summary: None,
            label: None,
        }
    }

    fn user(text: &str) -> ChatMessage {
        ChatMessage::User(vec![ToolContent::Text {
            text: text.to_owned(),
        }])
    }

    #[test]
    fn a_day_the_user_never_said_is_made_up() {
        for (request, day) in [
            ("Rappelle-moi à quinze heures d'appeler Alex", "demain"),
            ("Rappelle-moi à 15 h de sortir le chien", "le lendemain"),
            ("Remind me at 3 pm to call Alex", "tomorrow"),
        ] {
            let call = create(json!({ "daySaid": day }));
            assert!(made_up(&call, &[user(request)]), "{request}: {day}");
        }
    }

    fn answer(text: &str) -> ChatMessage {
        ChatMessage::Assistant {
            text: text.to_owned(),
            tool_calls: Vec::new(),
        }
    }

    fn tomorrow_made_up(messages: &[ChatMessage]) -> bool {
        made_up(&create(json!({ "daySaid": "demain" })), messages)
    }

    #[test]
    fn an_earlier_requests_day_is_its_own() {
        assert!(tomorrow_made_up(&[
            user("Rappelle-moi demain à 18 h d'appeler le garage"),
            ChatMessage::Tool {
                call_id: "m1".to_owned(),
                text: "Le garage, demain".to_owned(),
            },
            answer("C'est noté pour demain à 18 heures."),
            user("Rappelle-moi à quinze heures de sortir le chien"),
            // The turn's own answer, with the call, is no word of the user.
            answer("Demain ?"),
        ]));
    }

    #[test]
    fn the_day_of_a_question_and_of_what_it_answers_counts() {
        assert!(!tomorrow_made_up(&[
            user("Rappelle-moi à 9 h d'appeler Alex"),
            answer("Demain à 9 heures ?"),
            user("Oui"),
        ]));
        assert!(!tomorrow_made_up(&[
            user("Rappelle-moi demain"),
            answer("De quoi ?"),
            user("D'appeler Alex"),
            answer("À quelle heure ?"),
            user("À 9 h"),
        ]));
        // The question need not end the answer, nor be the last thing said.
        assert!(!tomorrow_made_up(&[
            user("Rappelle-moi demain d'appeler la banque"),
            answer("À quelle heure ? Je ne crée rien pour l'instant."),
            answer("Le téléchargement est fini."),
            user("À 9 h"),
        ]));
    }

    #[test]
    fn the_users_own_words_and_any_other_day_pass() {
        for (request, day) in [
            ("Rappelle-moi Demain à 9 h d'appeler Alex", "demain"),
            ("Remind me tomorrow at 9 to call Alex", "demain"),
            ("Le lendemain à 9 h", "demain"),
            ("Rappelle-moi le quinze à midi", "le 15"),
            ("Chaque lundi à 20 h, les poubelles", "tous les lundis"),
            ("Ce soir à 18 h, le pain", "aujourd'hui"),
            ("Rappelle-moi à 18 h", ""),
        ] {
            let call = create(json!({ "daySaid": day }));
            assert!(!made_up(&call, &[user(request)]), "{request}: {day}");
        }
        let request = [user("Rappelle-moi à 18 h")];
        assert!(!made_up(&create(json!({ "at": "x" })), &request));
    }
}
