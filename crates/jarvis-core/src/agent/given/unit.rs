//! The unit of a delay comes from the user: a tool that takes their own words
//! for it (`timeSaid`) is not run with « heures » or « minutes » they never
//! said. Asked for « un minuteur de dix », the model wrote « dix minutes »
//! once and « dix heures » the next time (JAR-526).

use jarvis_protocol::said_length::{DAY_PARTS, FROM_NOW, TIMERS, Unit, lasts_as_long};
use jarvis_protocol::{ChatMessage, ToolCall};

use super::request;

mod en;
mod fr;

use std::sync::LazyLock;

/// The argument that holds the user's own words for the time or the delay.
pub(super) const TIME_SAID: &str = "timeSaid";

/// What follows a clock lead when it announces no hour.
static NO_HOUR: LazyLock<Vec<&'static str>> =
    LazyLock::new(|| fr::NO_HOUR.iter().chain(en::NO_HOUR).copied().collect());

/// Hours of the clock with a name of their own.
static NAMED_HOURS: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    fr::NAMED_HOURS
        .iter()
        .chain(en::NAMED_HOURS)
        .copied()
        .collect()
});

/// Words before an hour of the clock.
static CLOCK_LEADS: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    fr::CLOCK_LEADS
        .iter()
        .chain(en::CLOCK_LEADS)
        .copied()
        .collect()
});

/// Parts of an hour, which the model may write in minutes.
static PARTS: LazyLock<Vec<&'static str>> =
    LazyLock::new(|| fr::PARTS.iter().chain(en::PARTS).copied().collect());

/// The words `call` gives for a delay, when they are one: they name a unit,
/// and are no hour of the clock.
pub(super) fn delay<'a>(call: &'a ToolCall, messages: &[ChatMessage]) -> Option<&'a str> {
    let said = call.arguments.get(TIME_SAID)?.as_str()?;
    let units = units(said);
    let clock = units.contains(&Unit::Hour) && is_clock(said, messages);
    (!units.is_empty() && !clock).then_some(said)
}

/// Whether `call` gives a delay in a unit the request does not say.
pub(super) fn made_up(call: &ToolCall, messages: &[ChatMessage]) -> bool {
    let Some(said) = delay(call, messages) else {
        return false;
    };
    let units = units(said);
    // A longer unit may be written in a shorter one: « une heure et demie »
    // is 90 minutes.
    let gives = |found: &[Unit]| {
        found
            .iter()
            .any(|unit| units.iter().any(|written| written <= unit))
    };
    !request::says(
        messages,
        |text| {
            names(text, PARTS.as_slice()) || lasts_as_long(text, said) || gives(&self::units(text))
        },
        // « En minutes ou en heures ? » gives neither.
        |text| {
            let mut asked = self::units(text);
            asked.dedup();
            asked.len() == 1 && gives(&asked)
        },
    )
}

/// Whether the hours of `said` are of the clock: no word makes them a delay,
/// and they or the request follow « à », or the request gives no delay.
fn is_clock(said: &str, messages: &[ChatMessage]) -> bool {
    let delay = |text: &str| names(text, TIMERS) || follows(text, FROM_NOW, DAY_PARTS);
    !follows(said, FROM_NOW, DAY_PARTS)
        && (gives_an_hour(said)
            || request::says(messages, gives_an_hour, gives_an_hour)
            || !(delay(said) || request::says(messages, delay, delay)))
}

/// Whether `text` announces an hour of the clock: « à neuf », « midi ».
fn gives_an_hour(text: &str) -> bool {
    follows(text, CLOCK_LEADS.as_slice(), NO_HOUR.as_slice()) || names(text, NAMED_HOURS.as_slice())
}

/// Whether a word of `text` other than one of `but` comes just after one of
/// `leads`.
fn follows(text: &str, leads: &[&str], but: &[&str]) -> bool {
    let text = text.to_lowercase();
    let words: Vec<&str> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    words
        .windows(2)
        .any(|pair| leads.contains(&pair[0]) && !but.contains(&pair[1]))
}

/// Whether `text` holds one of `wanted`.
fn names(text: &str, wanted: &[&str]) -> bool {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| wanted.contains(&word))
}

/// The units `text` names: whole words, or written against a number
/// (« 1h30 », « 10min », « 18:30 »). A letter alone needs its number: « s'il
/// te plaît » says no second.
fn units(text: &str) -> Vec<Unit> {
    let text = text
        .to_lowercase()
        .replace('\u{2019}', "'")
        .replace("s'il", "");
    let mut units = Vec::new();
    let mut after_number = false;
    if text
        .as_bytes()
        .windows(3)
        .any(|three| three[0].is_ascii_digit() && three[1] == b':' && three[2].is_ascii_digit())
    {
        units.push(Unit::Hour);
    }
    for word in text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
    {
        let name = word.trim_start_matches(|c: char| c.is_ascii_digit());
        let counted = after_number || name.len() < word.len();
        let letters = name
            .split(|c: char| c.is_ascii_digit())
            .next()
            .unwrap_or_default();
        if counted || letters.len() > 1 {
            units.extend(Unit::of(letters));
        }
        after_number = name.is_empty();
    }
    units
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{ChatMessage, PluginId, ToolCall, ToolCallId, ToolContent};
    use serde_json::json;

    use super::made_up;

    fn create(time_said: &str, text: &str) -> ToolCall {
        ToolCall {
            id: ToolCallId::new("c1"),
            plugin_id: PluginId::new("jarvis.reminders"),
            tool: "reminders.create".to_owned(),
            arguments: json!({ "timeSaid": time_said, "text": text }),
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
    fn a_unit_the_user_never_said_is_made_up() {
        for (request, said, text) in [
            ("Mets un minuteur de dix", "dans dix minutes", "Minuteur"),
            ("Mets un minuteur, pendant dix", "dix heures", "Minuteur"),
            (
                "Un minuteur de dix s'il te plaît",
                "dix secondes",
                "Minuteur",
            ),
            ("Un minuteur de dix minutes", "dix heures", "Minuteur"),
            (
                "Rappelle-moi le four dans dix",
                "dans dix heures",
                "le four",
            ),
            ("Set a timer for ten", "ten minutes", "Timer"),
            ("Les fours dans dix", "dans dix heures", "les fours"),
            (
                "Un minuteur de dix pour les pâtes",
                "dix heures",
                "les pâtes",
            ),
            ("Le four dans dix", "dans dix heures", "le four"),
            ("Rappelle-moi le four dans dix", "dix heures", "le four"),
            ("Un minuteur de 10 s'il te plaît", "10 secondes", "Minuteur"),
            (
                "Un minuteur de dix à partir de maintenant",
                "dix heures",
                "Minuteur",
            ),
        ] {
            let call = create(said, text);
            assert!(made_up(&call, &[user(request)]), "{request}: {said}");
        }
    }

    #[test]
    fn a_unit_the_user_said_and_an_hour_of_the_clock_pass() {
        for (request, said, text) in [
            ("Mets un minuteur de 10 minutes", "dix minutes", "Minuteur"),
            ("Un minuteur de 10min", "dix minutes", "Minuteur"),
            ("Un minuteur de 5 m", "5 minutes", "Minuteur"),
            ("Un minuteur de 10 minuttes", "10 minutes", "Minuteur"),
            ("minuteur 10 munites stp", "10 minutes", "Minuteur"),
            ("minuteur 90 minutes", "1h30", "Minuteur"),
            ("minuteur 10 mns", "10 minutes", "Minuteur"),
            ("Le four dans 2 eures", "dans 2 heures", "le four"),
            ("Un minuteur d'1h30", "une heure trente", "Minuteur"),
            ("Un minuteur d'un quart d'heure", "15 minutes", "Minuteur"),
            ("Set a timer for ten minutes", "dix minutes", "Minuteur"),
            ("Rappelle-moi le four à dix", "à dix heures", "le four"),
            ("Rappelle-moi le four pour dix", "dix heures", "le four"),
            ("Mets un minuteur de dix", "dix", "Minuteur"),
            ("Mets un minuteur", "", "Minuteur"),
            ("Un minuteur d'une heure trente", "90 minutes", "Minuteur"),
            ("Un minuteur jusqu'à 18:30", "18 h 30", "Minuteur"),
            (
                "Le matin à dix, Alex",
                "dans la matinée à dix heures",
                "Alex",
            ),
            ("In the morning at ten", "in the morning at 10h", "Alex"),
            (
                "Rappelle-moi à dix d'acheter un minuteur",
                "à dix heures",
                "Acheter un minuteur",
            ),
        ] {
            let call = create(said, text);
            assert!(!made_up(&call, &[user(request)]), "{request}: {said}");
        }
        let mut other = create("", "");
        other.arguments = json!({ "text": "dix minutes" });
        assert!(!made_up(&other, &[user("Mets un minuteur de dix")]));
    }

    #[test]
    fn the_answer_to_jarvis_question_gives_the_unit() {
        let question = ChatMessage::Assistant {
            text: "En minutes ou en heures ?".to_owned(),
            tool_calls: Vec::new(),
        };
        let mut messages = [user("Mets un minuteur de dix"), question, user("minutes")];
        assert!(!made_up(&create("dix minutes", "Minuteur"), &messages));
        assert!(made_up(&create("dix heures", "Minuteur"), &messages));
        // The question named both, and the answer none.
        messages[2] = user("oui");
        assert!(made_up(&create("dix heures", "Minuteur"), &messages));
        messages[1] = ChatMessage::Assistant {
            text: "Dix minutes ?".to_owned(),
            tool_calls: Vec::new(),
        };
        assert!(!made_up(&create("dix minutes", "Minuteur"), &messages));
    }
}
