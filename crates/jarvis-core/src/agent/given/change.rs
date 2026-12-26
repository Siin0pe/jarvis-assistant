//! A change of a running timer carries the user's own length: the model works
//! out a new end from an old one, or without its seconds, so it is given the
//! words to write and the plugin counts (JAR-526).

use std::borrow::Cow;
use std::time::Duration;

use jarvis_protocol::said_length::{self, Change, SaidLength, Shift};
use jarvis_protocol::{ChatMessage, RequestedToolCall, ToolCall, ToolContent};
use serde_json::Value;

use super::number::{
    REMINDER_CREATE, REMINDER_SNOOZE, REMINDER_UPDATE, added, asks_for_a_whole, asks_how_much,
    reaches,
};
use super::request;
use super::unit::TIME_SAID;

/// What a change of a reminder's time comes to, against the request.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Moved {
    /// The words are those the request comes to: nothing else to check.
    Right,
    /// The call does not run; what the model reads.
    Wrong(Cow<'static, str>),
    /// The request does not tell.
    Untold,
}

/// Whether `call` changes a time as the request asks, as far as it says so for
/// sure. Between « prolonge le minuteur » and « cinq minutes », what Jarvis
/// said is not read: its words always vary (JAR-526).
pub(super) fn moved(call: &ToolCall, messages: &[ChatMessage]) -> Moved {
    let said = text_of(&call.arguments, TIME_SAID);
    let turns = turns(messages);
    let wanted = asked(&turns);
    match call.tool.as_str() {
        REMINDER_CREATE => {
            return match wanted.filter(|_| !wants_another(&turns)) {
                Some(Asked::Shift(shift)) => Moved::Wrong(Cow::Owned(format!(
                    "Not run: the user adds time to a running timer or takes some off, and wants \
                     no other one. Nothing was created. Find its id with reminders.list, then \
                     call reminders.update with timeSaid \"{shift}\" and no \"at\". If none runs, \
                     tell the user."
                ))),
                Some(Asked::HowMuch) => Moved::Wrong(Cow::Borrowed(HOW_MUCH)),
                Some(Asked::NoUnit) => Moved::Wrong(Cow::Borrowed(NO_UNIT)),
                _ => Moved::Untold,
            };
        }
        // « Repousse le rappel » that rings has its ten minutes.
        REMINDER_SNOOZE
            if matches!(wanted, Some(Asked::HowMuch | Asked::Unclear))
                && is_about_a_timer(&turns) =>
        {
            return Moved::Wrong(Cow::Borrowed(HOW_MUCH));
        }
        REMINDER_UPDATE if said.is_some() || text_of(&call.arguments, "at").is_some() => {}
        _ => return Moved::Untold,
    }
    let written = said.and_then(said_length::shift);
    let same = |length: Duration| said.and_then(said_length::whole_length) == Some(length);
    let number = |said: &str| said_length::read(said, true) == Some(SaidLength::NoUnit);
    match corrected(&turns).or(wanted) {
        Some(Asked::HowMuch | Asked::Unclear) => Moved::Wrong(Cow::Borrowed(HOW_MUCH)),
        Some(Asked::NoUnit) => Moved::Wrong(Cow::Borrowed(NO_UNIT)),
        Some(Asked::Shift(shift)) if written == Some(shift) => Moved::Right,
        Some(Asked::Shift(shift)) => Moved::Wrong(Cow::Owned(format!(
            "Not run: the user adds time or takes some off, and you never work out the new end. \
             Nothing was changed. Call the tool again now, without asking, with the same id, \
             timeSaid \"{shift}\" and no \"at\"."
        ))),
        Some(Asked::Whole(length)) if same(length) => Moved::Right,
        Some(Asked::Whole(length)) if said.is_none_or(number) || written.is_some() => {
            Moved::Wrong(Cow::Owned(format!(
                "Not run: the user gives a whole new length, and you never work out its end. \
                 Nothing was changed. Call the tool again now, without asking, with the same \
                 arguments and timeSaid \"{}\".",
                said_length::in_words(length)
            )))
        }
        // « Rajoute cinq minutes, non dix »: the model reads which one holds.
        None if written.is_some_and(|shift| holds(messages, shift.length)) => Moved::Right,
        _ if added(call, messages) => Moved::Wrong(Cow::Borrowed(LENGTH_ADDED)),
        Some(Asked::Whole(_)) | None => Moved::Untold,
    }
}

/// What the model reads for a time it made up: the user wants more time or
/// less, and did not say how much.
const HOW_MUCH: &str = "Not run: the user wants more time or less, and did not say how much. \
     Nothing was changed. Ask them, in one short question, by how many minutes. Propose no number, \
     and do not say that anything was done.";

/// What the model reads for a time made up from a number alone.
const NO_UNIT: &str = "Not run: the user gave a number alone for the time to add or take off. \
     Nothing was changed. Ask them, in one short question, whether it is minutes or hours.";

/// What the model reads for a length the user adds, written as a whole one,
/// when the request does not tell how much for sure.
const LENGTH_ADDED: &str = "Not run: the user seems to add time or take some off, and timeSaid is \
     read as the whole new length, counted from now. Nothing was changed. Call the tool again now, \
     without asking. If they add time, write timeSaid as \"rajoute 5 minutes\"; if they take some \
     off, as \"enlève 5 minutes\", with their own number. If they gave a new hour or another \
     length, write the new date in \"at\" and leave timeSaid empty.";

/// Whether `text` holds one of `words`, in any case.
fn holds_one(text: &str, words: &[&str]) -> bool {
    let text = text.to_lowercase().replace('\u{2019}', "'");
    words.iter().any(|word| text.contains(word))
}

/// How Jarvis says that nothing is left to change.
const NONE_RUNS: &[&str] = &[
    "aucun minut",
    "aucune minut",
    "pas de timer",
    "plus actif",
    "rien en cours",
    "ne trouve",
    "nouveau ?",
    "aucun rappel",
    "aucun timer",
    "aucun ne",
    "aucun en",
    "pas de minut",
    "plus de minut",
    "rien à",
    "n'y en a",
    "est terminé",
    "déjà terminé",
    "est fini",
    "déjà fini",
    "a sonné",
    "déjà sonné",
    "relanc",
    "no timer",
    "no running",
];

/// Whether the newest of `turns` wants a new timer after all: « minuteur cinq
/// minutes », or any length once Jarvis said that none runs.
fn wants_another(turns: &[Turn<'_>]) -> bool {
    let [newest, ..] = turns else {
        return false;
    };
    let text = newest.said;
    if said_length::shift(text).is_some() || said_length::mentions_none(text) {
        return false;
    }
    names_a_timer(text) && !request::asks_which(newest.before)
        || holds_one(newest.before, NONE_RUNS)
}

/// Whether `text` names a timer.
fn names_a_timer(text: &str) -> bool {
    holds_one(text, said_length::TIMERS)
}

/// Whether `request` takes time off (`true`) or adds some (`false`), read from
/// its verb when some of its words are unknown: « prolonge le minuteur pour
/// Paul ». `None` when it says no: « ne prolonge pas ».
fn direction(request: &str) -> Option<bool> {
    said_length::takes_time_off(request).or_else(|| {
        let refused = holds_one(request, &[" pas", "not ", "n't "]);
        let less = holds_one(
            request,
            &["raccourc", "enlèv", "enlev", "rédui", "retir", "shorten"],
        );
        let more = holds_one(
            request,
            &["prolong", "rallong", "rajout", "ajout", "extend", "add "],
        );
        (!refused && less != more).then_some(less)
    })
}

/// Whether `text` asks for more time or less on a timer, in words not all
/// known, and gives no length and no hour.
fn lacks_how_much(text: &str) -> bool {
    let until = [
        "à ", "jusqu", "demain", "ce soir", " to ", "until", "tomorrow",
    ];
    names_a_timer(text)
        && said_length::lacks_a_length(text)
        && direction(text).is_some()
        && !holds_one(text, &until)
}

/// The length of the delay `text`.
fn length_in(text: &str) -> Option<Duration> {
    match said_length::read(text, true) {
        Some(SaidLength::Of(length)) => Some(length),
        _ => None,
    }
}

/// The length `text` answers with to `request`. For a timer, « 1h30 » is no
/// hour of the clock, and a number alone is of the unit Jarvis asked for:
/// « De combien de minutes ? ».
fn answer_to(request: &str, before: &str, text: &str) -> Option<Duration> {
    let found = said_length::answered_length(text);
    if found.is_some() || moves_to_an_hour(request) {
        return found;
    }
    let minutes = holds_one(before, &["minute"]) && !holds_one(before, &["heure", "hour"]);
    if said_length::is_bare_number(text) && minutes {
        return length_in(&format!("{text} minutes"));
    }
    // « 1h30 » alone may be of the clock, « dans 1h30 » is not.
    length_in(&format!("dans {text}")).filter(|_| !names_a_timer(text) && !text.contains(':'))
}

/// Whether the request of `turns` that gives no length is about a timer.
fn is_about_a_timer(turns: &[Turn<'_>]) -> bool {
    turns
        .iter()
        .find(|turn| said_length::lacks_a_length(turn.said))
        .is_some_and(|turn| names_a_timer(turn.said))
}

/// Whether `request` may be about a reminder that is no timer: « neuf heures »
/// is then an hour of the clock.
fn moves_to_an_hour(request: &str) -> bool {
    holds_one(request, &["rappel", "reminder", "réveil", "alarm"])
        || holds_one(
            request,
            &[
                "décal", "decal", "repouss", "déplac", "avanc", "report", "recul",
            ],
        ) && !names_a_timer(request)
}

/// The text of the argument `name`, unless it is blank.
fn text_of<'a>(arguments: &'a Value, name: &str) -> Option<&'a str> {
    let text = arguments.get(name)?.as_str()?;
    (!text.trim().is_empty()).then_some(text)
}

/// A message of the user, with what Jarvis said just before it.
#[derive(Debug, Clone, Copy)]
struct Turn<'a> {
    said: &'a str,
    before: &'a str,
    /// Whether a reminder was made or changed for it.
    done: bool,
}

/// The tools that end a request once one ran for it. The conversation gives
/// the calls that did what they asked (`prompt/past_turn.rs`): a sentence of
/// Jarvis that claims it proves nothing.
const CHANGING: &[&str] = &[
    REMINDER_CREATE,
    REMINDER_UPDATE,
    REMINDER_SNOOZE,
    "reminders.cancel",
    "reminders.done",
];

/// The messages of the user, the newest first. The note that may follow their
/// words in one message (`prompt.rs`) is no word of theirs. Of what Jarvis said
/// before one, the last text is kept.
fn turns(messages: &[ChatMessage]) -> Vec<Turn<'_>> {
    let mut turns: Vec<Turn<'_>> = Vec::new();
    let mut done = false;
    for message in messages.iter().rev() {
        match message {
            ChatMessage::User(parts) => {
                let said = parts.iter().find_map(|part| match part {
                    ToolContent::Text { text } => Some(text.as_str()),
                    _ => None,
                });
                turns.push(Turn {
                    said: said.unwrap_or_default(),
                    before: "",
                    done: std::mem::take(&mut done),
                });
            }
            ChatMessage::Assistant { text, tool_calls } => {
                let changes = |call: &RequestedToolCall| CHANGING.contains(&call.name.as_str());
                done |= tool_calls.iter().any(changes);
                if let Some(turn) = turns.last_mut()
                    && turn.before.is_empty()
                    && !text.trim().is_empty()
                {
                    turn.before = text;
                }
            }
            _ => {}
        }
    }
    turns
}

/// What the request asks of a time, for sure.
#[derive(Debug, Clone, Copy)]
enum Asked {
    /// Time added or taken off.
    Shift(Shift),
    /// A whole new length.
    Whole(Duration),
    /// Time added or taken off, with no length: only the user can say it.
    HowMuch,
    /// Time added or taken off by a number alone.
    NoUnit,
    /// An answer to « de combien ? » that gives no length for sure. It may be
    /// about a new reminder too.
    Unclear,
}

/// The new length « non, plutôt cinq » gives a timer asked for in the message
/// just before: its unit is the one said there. « De combien le prolonger ? »
/// makes it something else.
fn corrected(turns: &[Turn<'_>]) -> Option<Asked> {
    let [newest, older, ..] = turns else {
        return None;
    };
    said_length::corrected_length(newest.said, older.said)
        .filter(|_| !asks_how_much(newest.before))
        .map(Asked::Whole)
}

/// Whether the request holds `length` beside another one.
fn holds(messages: &[ChatMessage], length: Duration) -> bool {
    let said = |text: &str| said_length::mentions(text, length);
    request::says(messages, said, |_| false)
}

/// What the newest of `turns` asks, or answers. What the user asked before is
/// read only when it lacked its length, or when Jarvis asks which reminder:
/// « rajoute cinq minutes », « C'est fait. », « décale le dentiste à demain »
/// adds nothing.
fn asked(turns: &[Turn<'_>]) -> Option<Asked> {
    let [
        Turn {
            said: text, before, ..
        },
        older @ ..,
    ] = turns
    else {
        return None;
    };
    if let Some(shift) = said_length::shift(text) {
        return Some(Asked::Shift(shift));
    }
    if let Some(less) = said_length::takes_time_off(text) {
        return Some(length_meant(text, older).map_or(Asked::HowMuch, |length| {
            Asked::Shift(Shift { less, length })
        }));
    }
    if lacks_how_much(text) {
        return Some(Asked::HowMuch);
    }
    // « Lequel ? », « le minuteur de vingt minutes » names it.
    if request::asks_which(before) && !asks_how_much(before) {
        return asked(older).filter(|_| said_length::names_one(text));
    }
    let length = said_length::whole_length(text);
    let change = said_length::change(text);
    // « Vingt minutes en tout », « mets-le à vingt minutes »
    if asks_for_a_whole(text) || change == Change::Whole && reaches(text) {
        return length.map(Asked::Whole);
    }
    let Some(request) = open_request(older) else {
        // « Prolonge de cinq minutes », « C'est fait. », « non, dix minutes »
        if change == Change::Length
            && length.is_some()
            && gave_a_shift(older)
            && said_length::says_only_a_length(text)
        {
            return Some(Asked::Unclear);
        }
        let sets = !before.contains('?') || change == Change::Whole && !asks_how_much(before);
        return length.filter(|_| sets).map(Asked::Whole);
    };
    let length = answer_to(request, before, text).or_else(|| {
        // « Cinq », « Minutes ou heures ? », « minutes »
        let number = older.first().map(|turn| turn.said);
        let number = number.filter(|said| said_length::is_bare_number(said))?;
        let unit = text.to_lowercase();
        let unit = unit.trim_matches(|c: char| !c.is_alphanumeric());
        let unit = unit.trim_start_matches("en ").trim_start_matches("des ");
        ["minute", "heure", "hour", "second"]
            .iter()
            .any(|known| unit.starts_with(known) && !unit.contains(' '))
            .then(|| length_in(&format!("dans {number} {unit}")))
            .flatten()
    });
    let Some(length) = length else {
        if said_length::is_bare_number(text) && !moves_to_an_hour(request) {
            return Some(Asked::NoUnit);
        }
        // « Tu veux en faire la durée totale ? », « oui » is about the length given.
        let given = older
            .first()
            .is_some_and(|turn| said_length::answered_length(turn.said).is_some());
        return (!given && is_an_answer(request, before, text)).then_some(Asked::Unclear);
    };
    if said_length::whole_length(text).is_none()
        && (moves_to_an_hour(request) || is_an_hour(before, length))
    {
        return None;
    }
    if !said_length::says_only_a_length(text) {
        return holds_one(text, &["minute", "second"]).then_some(Asked::Unclear);
    }
    let less = direction(request)?;
    // « Raccourcis le minuteur », « À combien de minutes ? »
    let whole = less && asks_where_it_ends(before);
    Some(if whole {
        Asked::Whole(length)
    } else {
        Asked::Shift(Shift { less, length })
    })
}

/// Whether the last question of `text` asks how long a timer taken down lasts in
/// the end, and not how much is taken off it: « De combien réduire la durée
/// totale ? ».
fn asks_where_it_ends(text: &str) -> bool {
    let takes_off = [
        "rédui", "retir", "enlev", "enlèv", "raccourc", "en moins", "shorten",
    ];
    text.split_inclusive(['.', '!', '?'])
        .rfind(|sentence| sentence.contains('?') || asks_how_much(sentence))
        .is_some_and(|asked| {
            let by = holds_one(asked, &["de combien"]);
            asks_for_a_whole(asked)
                && !by
                && (holds_one(asked, &["à combien", "doit-il durer"])
                    || !holds_one(asked, &takes_off))
        })
}

/// The longest time added to a timer by a length that may be an hour of the
/// clock, proposed: « neuf heures » is one, « deux heures » is a length.
const LONGEST_ADDED: Duration = Duration::from_hours(5);

/// Whether a length said in hours is an hour of the clock: « Jusqu'à quelle
/// heure ? », « 14h30 ».
fn is_an_hour(before: &str, length: Duration) -> bool {
    length > LONGEST_ADDED || holds_one(before, &["quelle heure", "quand", "what time", "when"])
}

/// Words that give up on a request, or make it one for a moment of the day.
const NO_LENGTH: &[&str] = &[
    "laisse",
    "oublie",
    "annul",
    "tant pis",
    "rien",
    "stop",
    "cancel",
    "never mind",
    "midi",
    "minuit",
    "demain",
    "soir",
    "matin",
    "noon",
    "midnight",
    "tomorrow",
    "rappel",
    "remind",
    "préviens",
];

/// Words that ask for a new timer.
const NEW_ONE: &[&str] = &[
    "un minuteur",
    "une minuterie",
    "un timer",
    "a timer",
    "un nouveau",
    "un autre",
];

/// How Jarvis offers a new timer when none runs: « Tu veux en lancer un ? ».
const OFFERS: &[&str] = &[
    " un ?",
    " une ?",
    "nouveau",
    "nouvelle",
    "un autre",
    "relanc",
    " one?",
    "a new",
    "lancer un",
    "créer un",
    "mettre un",
];

/// The most words of an answer that is no request of its own, proposed: « je
/// ne sais pas », « celui des pâtes ».
const ANSWER_WORDS: usize = 4;

/// Whether `text` answers Jarvis about a request that lacks its length, and
/// asks for nothing else.
fn is_short(text: &str) -> bool {
    text.split_whitespace().count() <= ANSWER_WORDS && !holds_one(text, NO_LENGTH)
}

/// Whether `text` answers `before`, about `request` for a timer, and still
/// gives no length: « quelques minutes », « le minuteur des pâtes », « oui ».
/// « Oui » to « Je rajoute cinq minutes ? » gives one.
fn is_an_answer(request: &str, before: &str, text: &str) -> bool {
    names_a_timer(request)
        && (is_short(text) || said_length::names_one(text) && !holds_one(text, NO_LENGTH))
        && said_length::mentions_none(before)
}

/// The request for more time or less that `turns` leave with no length: no tool
/// did it yet, and only short answers came since.
fn open_request<'a>(turns: &[Turn<'a>]) -> Option<&'a str> {
    let [newest, older @ ..] = turns else {
        return None;
    };
    if newest.done {
        return None;
    }
    let text = newest.said;
    if said_length::lacks_a_length(text) {
        return Some(text);
    }
    // « Aucun minuteur ne s'appelle pâtes, il y a riz. » offers no new one.
    let last = text.trim_end_matches(['.', '!', ' ']).to_lowercase();
    let offered = holds_one(newest.before, NONE_RUNS)
        && holds_one(newest.before, OFFERS)
        && !last.starts_with("non");
    let over = ["merci", "non merci", "thanks", "no thanks"].contains(&last.as_str());
    let new = offered || over || holds_one(text, NEW_ONE);
    let which = request::asks_which(newest.before);
    let named = said_length::names_one(text) && (which || !holds_one(text, NO_LENGTH));
    let answers = !new && (is_short(text) || named);
    open_request(older).filter(|_| answers)
}

/// Whether the newest of `turns` added time or took some off.
fn gave_a_shift(turns: &[Turn<'_>]) -> bool {
    let [newest, older @ ..] = turns else {
        return false;
    };
    said_length::shift(newest.said).is_some()
        || said_length::answered_length(newest.said).is_some() && open_request(older).is_some()
}

/// The length « ajoute-les » or « de plus » is about: the one given just
/// before, to a request that lacked it.
fn length_meant(text: &str, older: &[Turn<'_>]) -> Option<Duration> {
    let text = text.to_lowercase();
    let text = text.trim_end_matches(|c: char| !c.is_alphanumeric());
    let meant = text.ends_with("-les")
        || text.ends_with(" les")
        || ["de plus", "en plus", "de moins", "en moins"].contains(&text);
    let [given, before @ ..] = older else {
        return None;
    };
    said_length::answered_length(given.said).filter(|_| meant && open_request(before).is_some())
}

/// How the reminders say that a change was made (`Reminder updated: was …`).
const UPDATED: &str = "Reminder updated";

/// Whether `call` adds or takes off what a call of this turn already did, for
/// the same reminder: done twice, it would count twice. `run` are the calls of
/// the same answer.
pub(super) fn is_repeated(
    call: &ToolCall,
    run: &[(String, ToolCall)],
    messages: &[ChatMessage],
) -> bool {
    let change = |arguments: &Value| {
        let shift = said_length::shift(text_of(arguments, TIME_SAID)?)?;
        Some((text_of(arguments, "id")?.to_owned(), shift))
    };
    let Some(wanted) = change(&call.arguments).filter(|_| call.tool == REMINDER_UPDATE) else {
        return false;
    };
    let turn = messages
        .iter()
        .rev()
        .take_while(|message| !matches!(message, ChatMessage::User(_)));
    let changed = |id: &str| {
        turn.clone().any(|message| {
            matches!(message, ChatMessage::Tool { call_id, text }
                if call_id == id && text.contains(UPDATED))
        })
    };
    let earlier = turn
        .clone()
        .filter_map(|message| match message {
            ChatMessage::Assistant { tool_calls, .. } => Some(tool_calls),
            _ => None,
        })
        .flatten()
        .filter(|earlier| changed(&earlier.id))
        .filter_map(|earlier| serde_json::from_str(&earlier.arguments).ok())
        .any(|arguments: Value| change(&arguments).as_ref() == Some(&wanted));
    earlier
        || run.iter().any(|(_, other)| {
            other.tool == REMINDER_UPDATE && change(&other.arguments).as_ref() == Some(&wanted)
        })
}

#[cfg(test)]
mod tests;
