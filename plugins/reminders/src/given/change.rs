//! A change of a running timer carries the user's own length: the model works
//! out a new end from an old one, or without its seconds, so it is given the
//! words to write and the plugin counts (JAR-526).

use std::borrow::Cow;
use std::time::Duration;

use jarvis_protocol::SaidTurn;
use serde_json::{Map, Value};

use super::delay::{self, TIME_SAID, asks_for_a_whole, asks_how_much, reaches};
use super::request;
use crate::names::RemindersTool;
use crate::said_length::{self, Change, SaidLength, Shift};

mod en;
mod fr;

/// What a change of a reminder's time comes to, against the request.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Moved {
    /// The words are those the request comes to: nothing else to check.
    Right,
    /// The call does not run; what the model reads.
    Wrong(Cow<'static, str>),
    /// The call runs with these words, the user's, for its `timeSaid`: the
    /// model never works out the new end.
    Rewrite {
        words: String,
        /// Whether the model's `at` stays.
        keeps_at: bool,
    },
    /// The request does not tell.
    Untold,
}

/// Whether `call` changes a time as the request asks, as far as it says so for
/// sure. Between « prolonge le minuteur » and « cinq minutes », what Jarvis
/// said is not read: its words always vary (JAR-526).
pub(super) fn moved(
    tool: RemindersTool,
    arguments: &Map<String, Value>,
    turns: &[SaidTurn],
) -> Moved {
    let said = text_of(arguments, TIME_SAID);
    let wanted = asked(turns);
    match tool {
        RemindersTool::Create => {
            return match wanted.filter(|_| !wants_another(turns)) {
                Some(Asked::Shift(shift)) => Moved::Wrong(Cow::Owned(format!(
                    "Not run: the user adds time to a running timer or takes some off, and wants \
                     no other one. Nothing was created. Find its id with reminders.list, then \
                     call reminders.update with timeSaid \"{shift}\" and empty \"day\" and \"time\". If none runs, \
                     tell the user."
                ))),
                Some(Asked::HowMuch) => Moved::Wrong(Cow::Borrowed(HOW_MUCH)),
                Some(Asked::NoUnit) => Moved::Wrong(Cow::Borrowed(NO_UNIT)),
                _ => Moved::Untold,
            };
        }
        // « Repousse le rappel » that rings has its ten minutes.
        RemindersTool::Snooze
            if matches!(wanted, Some(Asked::HowMuch | Asked::Unclear))
                && is_about_a_timer(turns) =>
        {
            return Moved::Wrong(Cow::Borrowed(HOW_MUCH));
        }
        RemindersTool::Update
            if said.is_some()
                || ["at", "day", "time"]
                    .iter()
                    .any(|date| text_of(arguments, date).is_some()) => {}
        _ => return Moved::Untold,
    }
    let written = said.and_then(said_length::shift);
    let same = |length: Duration| said.and_then(said_length::whole_length) == Some(length);
    let number = |said: &str| said_length::read(said, true) == Some(SaidLength::NoUnit);
    match corrected(turns).or(wanted) {
        Some(Asked::HowMuch | Asked::Unclear) => Moved::Wrong(Cow::Borrowed(HOW_MUCH)),
        Some(Asked::NoUnit) => Moved::Wrong(Cow::Borrowed(NO_UNIT)),
        Some(Asked::Shift(shift)) if written == Some(shift) => Moved::Right,
        Some(Asked::Shift(shift)) => Moved::Rewrite {
            words: shift.to_string(),
            keeps_at: false,
        },
        Some(Asked::Whole(length)) if same(length) => Moved::Right,
        Some(Asked::Whole(length)) if said.is_none_or(number) || written.is_some() => {
            Moved::Rewrite {
                words: said_length::in_words(length),
                keeps_at: true,
            }
        }
        // « Rajoute cinq minutes, non dix »: the model reads which one holds.
        None if written.is_some_and(|shift| holds_length(turns, shift.length)) => Moved::Right,
        _ if delay::added(tool, arguments, turns) => Moved::Wrong(Cow::Borrowed(LENGTH_ADDED)),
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
     length, write it in \"day\" and \"time\" and leave timeSaid empty.";

/// Whether `text`, in any case and with any apostrophe, holds one of the words
/// of any language list.
fn holds(text: &str, lists: &[&[&str]]) -> bool {
    let text = text.to_lowercase().replace('\u{2019}', "'");
    lists
        .iter()
        .any(|words| words.iter().any(|word| text.contains(word)))
}

/// Whether `text`, lower case, starts with one of the words of any list.
fn starts_with_any(text: &str, lists: &[&[&str]]) -> bool {
    lists
        .iter()
        .any(|words| words.iter().any(|word| text.starts_with(word)))
}

/// Whether `text`, lower case, ends with one of the words of any list.
fn ends_with_any(text: &str, lists: &[&[&str]]) -> bool {
    lists
        .iter()
        .any(|words| words.iter().any(|word| text.ends_with(word)))
}

/// Whether `text` is exactly one of the words of any list.
fn matches_any(text: &str, lists: &[&[&str]]) -> bool {
    lists.iter().any(|words| words.contains(&text))
}

/// How Jarvis says that nothing is left to change.
const NONE_RUNS: &[&[&str]] = &[fr::NONE_RUNS, en::NONE_RUNS];

/// Whether the newest of `turns` wants a new timer after all: « minuteur cinq
/// minutes », or any length once Jarvis said that none runs.
fn wants_another(turns: &[SaidTurn]) -> bool {
    let [newest, ..] = turns else {
        return false;
    };
    let text = newest.said.as_str();
    if said_length::shift(text).is_some() || said_length::mentions_none(text) {
        return false;
    }
    names_a_timer(text) && !request::asks_which(&newest.before) || holds(&newest.before, NONE_RUNS)
}

/// Whether `text` names a timer.
fn names_a_timer(text: &str) -> bool {
    holds(text, &[&said_length::TIMERS])
}

/// Whether `request` takes time off (`true`) or adds some (`false`), read from
/// its verb when some of its words are unknown: « prolonge le minuteur pour
/// Paul ». `None` when it says no: « ne prolonge pas ».
fn direction(request: &str) -> Option<bool> {
    said_length::takes_time_off(request).or_else(|| {
        let refused = holds(request, &[fr::REFUSED, en::REFUSED]);
        let less = holds(request, &[fr::LESS, en::LESS]);
        let more = holds(request, &[fr::MORE, en::MORE]);
        (!refused && less != more).then_some(less)
    })
}

/// Whether `text` asks for more time or less on a timer, in words not all
/// known, and gives no length and no hour.
fn lacks_how_much(text: &str) -> bool {
    names_a_timer(text)
        && said_length::lacks_a_length(text)
        && direction(text).is_some()
        && !holds(text, &[fr::UNTIL, en::UNTIL])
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
    let minutes = holds(before, &[fr::MINUTE, en::MINUTE]) && !holds(before, &[fr::HOUR, en::HOUR]);
    if said_length::is_bare_number(text) && minutes {
        return length_in(&format!("{text} minutes"));
    }
    // « 1h30 » alone may be of the clock, « dans 1h30 » is not.
    length_in(&format!("dans {text}")).filter(|_| !names_a_timer(text) && !text.contains(':'))
}

/// Whether the request of `turns` that gives no length is about a timer.
fn is_about_a_timer(turns: &[SaidTurn]) -> bool {
    turns
        .iter()
        .find(|turn| said_length::lacks_a_length(&turn.said))
        .is_some_and(|turn| names_a_timer(&turn.said))
}

/// Whether `request` may be about a reminder that is no timer: « neuf heures »
/// is then an hour of the clock.
fn moves_to_an_hour(request: &str) -> bool {
    holds(request, &[fr::REMINDERS, en::REMINDERS])
        || holds(request, &[fr::MOVE, en::MOVE]) && !names_a_timer(request)
}

/// The text of the argument `name`, unless it is blank.
fn text_of<'a>(arguments: &'a Map<String, Value>, name: &str) -> Option<&'a str> {
    let text = arguments.get(name)?.as_str()?;
    (!text.trim().is_empty()).then_some(text)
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
fn corrected(turns: &[SaidTurn]) -> Option<Asked> {
    let [newest, older, ..] = turns else {
        return None;
    };
    said_length::corrected_length(&newest.said, &older.said)
        .filter(|_| !asks_how_much(&newest.before))
        .map(Asked::Whole)
}

/// Whether the request holds `length` beside another one.
fn holds_length(turns: &[SaidTurn], length: Duration) -> bool {
    let said = |text: &str| said_length::mentions(text, length);
    request::says(turns, said, |_| false)
}

/// What the newest of `turns` asks, or answers. What the user asked before is
/// read only when it lacked its length, or when Jarvis asks which reminder:
/// « rajoute cinq minutes », « C'est fait. », « décale le dentiste à demain »
/// adds nothing.
fn asked(turns: &[SaidTurn]) -> Option<Asked> {
    let [newest, older @ ..] = turns else {
        return None;
    };
    let (text, before) = (newest.said.as_str(), newest.before.as_str());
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
        let number = older.first().map(|turn| turn.said.as_str());
        let number = number.filter(|said| said_length::is_bare_number(said))?;
        let unit = text.to_lowercase();
        let unit = unit.trim_matches(|c: char| !c.is_alphanumeric());
        let unit = fr::UNIT_PREFIXES
            .iter()
            .chain(en::UNIT_PREFIXES)
            .fold(unit, |unit, prefix| unit.trim_start_matches(prefix));
        if unit.contains(' ') {
            return None;
        }
        starts_with_any(unit, &[fr::UNITS, en::UNITS])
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
            .is_some_and(|turn| said_length::answered_length(&turn.said).is_some());
        return (!given && is_an_answer(request, before, text)).then_some(Asked::Unclear);
    };
    if said_length::whole_length(text).is_none()
        && (moves_to_an_hour(request) || is_an_hour(before, length))
    {
        return None;
    }
    if !said_length::says_only_a_length(text) {
        return holds(text, &[fr::UNIT_SHORT, en::UNIT_SHORT]).then_some(Asked::Unclear);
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
    text.split_inclusive(['.', '!', '?'])
        .rfind(|sentence| sentence.contains('?') || asks_how_much(sentence))
        .is_some_and(|asked| {
            let by = holds(asked, &[fr::BY, en::BY]);
            asks_for_a_whole(asked)
                && !by
                && (holds(asked, &[fr::WHOLE_ASKS, en::WHOLE_ASKS])
                    || !holds(asked, &[fr::TAKES_OFF, en::TAKES_OFF]))
        })
}

/// The longest time added to a timer by a length that may be an hour of the
/// clock, proposed: « neuf heures » is one, « deux heures » is a length.
const LONGEST_ADDED: Duration = Duration::from_hours(5);

/// Whether a length said in hours is an hour of the clock: « Jusqu'à quelle
/// heure ? », « 14h30 ».
fn is_an_hour(before: &str, length: Duration) -> bool {
    length > LONGEST_ADDED || holds(before, &[fr::TIME_WORDS, en::TIME_WORDS])
}

/// The most words of an answer that is no request of its own, proposed: « je
/// ne sais pas », « celui des pâtes ».
const ANSWER_WORDS: usize = 4;

/// Whether `text` answers Jarvis about a request that lacks its length, and
/// asks for nothing else.
fn is_short(text: &str) -> bool {
    text.split_whitespace().count() <= ANSWER_WORDS && !holds(text, &[fr::NO_LENGTH, en::NO_LENGTH])
}

/// Whether `text` answers `before`, about `request` for a timer, and still
/// gives no length: « quelques minutes », « le minuteur des pâtes », « oui ».
/// « Oui » to « Je rajoute cinq minutes ? » gives one.
fn is_an_answer(request: &str, before: &str, text: &str) -> bool {
    names_a_timer(request)
        && (is_short(text)
            || said_length::names_one(text) && !holds(text, &[fr::NO_LENGTH, en::NO_LENGTH]))
        && said_length::mentions_none(before)
}

/// The request for more time or less that `turns` leave with no length: no tool
/// did it yet, and only short answers came since.
fn open_request(turns: &[SaidTurn]) -> Option<&str> {
    let [newest, older @ ..] = turns else {
        return None;
    };
    if newest.done {
        return None;
    }
    let text = newest.said.as_str();
    if said_length::lacks_a_length(text) {
        return Some(text);
    }
    // « Aucun minuteur ne s'appelle pâtes, il y a riz. » offers no new one.
    let last = text.trim_end_matches(['.', '!', ' ']).to_lowercase();
    let offered = holds(&newest.before, NONE_RUNS)
        && holds(&newest.before, &[fr::OFFERS, en::OFFERS])
        && !starts_with_any(&last, &[fr::NO_OFFER, en::NO_OFFER]);
    let over = matches_any(&last, &[fr::OVER, en::OVER]);
    let new = offered || over || holds(text, &[fr::NEW_ONE, en::NEW_ONE]);
    let which = request::asks_which(&newest.before);
    let named =
        said_length::names_one(text) && (which || !holds(text, &[fr::NO_LENGTH, en::NO_LENGTH]));
    let answers = !new && (is_short(text) || named);
    open_request(older).filter(|_| answers)
}

/// Whether the newest of `turns` added time or took some off.
fn gave_a_shift(turns: &[SaidTurn]) -> bool {
    let [newest, older @ ..] = turns else {
        return false;
    };
    said_length::shift(&newest.said).is_some()
        || said_length::answered_length(&newest.said).is_some() && open_request(older).is_some()
}

/// The length « ajoute-les » or « de plus » is about: the one given just
/// before, to a request that lacked it.
fn length_meant(text: &str, older: &[SaidTurn]) -> Option<Duration> {
    let text = text.to_lowercase();
    let text = text.trim_end_matches(|c: char| !c.is_alphanumeric());
    let meant = ends_with_any(text, &[fr::MEANT_SUFFIXES, en::MEANT_SUFFIXES])
        || matches_any(text, &[fr::MEANT_EXACT, en::MEANT_EXACT]);
    let [given, before @ ..] = older else {
        return None;
    };
    said_length::answered_length(&given.said).filter(|_| meant && open_request(before).is_some())
}

#[cfg(test)]
mod tests;
