//! What the model reads at each turn: the system prompt and the conversation
//! (spec §6.2, step 1).

use std::fmt::Write as _;

use jarvis_protocol::{ChatMessage, Lang, ToolContent, Turn, TurnContext, UserInput};

use super::skills::{LOAD_SKILL, Skill};

/// Sent after the 12th tool step, with the tools removed, so the model says
/// what it did and what is left instead of going on (spec §6.2).
pub(crate) const WRAP_UP: &str = "You reached the limit of 12 tool steps for this request. \
Do not call any tool. In one or two short spoken sentences, say what you did and what is \
left to do.";

/// The system prompt. Kept short (spec §6.2: at most 2,000 tokens): skills
/// are listed by name with one line each, and read on demand.
pub(crate) fn system_prompt(context: &TurnContext, skills: &[Skill]) -> String {
    let language = match context.turn.lang {
        Lang::Fr => "French",
        Lang::En => "English",
    };
    let mut prompt = format!(
        "You are Jarvis, a voice assistant running locally on the user's Windows PC.\n\
         Answer in {language}.\n\
         Your answers are read aloud: write plain sentences meant to be spoken. No Markdown, \
         no bullet lists, no tables, no emoji, and no abbreviations (write \"Monsieur\", not \
         \"M.\").\n\
         Use the tools when they help. When several tool calls form one plan, ask for them \
         in the same answer: the user sees and validates the plan at once.\n\
         It is now {now} (UTC); the user's time zone is {zone}.\n",
        now = utc_datetime(context.now_ms),
        zone = context.time_zone,
    );
    // Below, `writeln!` writes to a `String`, which cannot fail: its
    // `fmt::Result` is ignored on purpose.
    if !skills.is_empty() {
        let _ = writeln!(
            prompt,
            "Skills: call {LOAD_SKILL} with a skill's name to read it before following it."
        );
        for skill in skills {
            let _ = writeln!(prompt, "- {}: {}", skill.name, skill.summary);
        }
    }
    for extra in &context.extra_context {
        let _ = writeln!(prompt, "{extra}");
    }
    prompt
}

/// The conversation: system prompt, the session's previous turns (request
/// and answer, including the part kept from an interrupted turn), then the
/// current request.
pub(crate) fn conversation(context: &TurnContext, skills: &[Skill]) -> Vec<ChatMessage> {
    let history = context
        .session
        .turns
        .iter()
        .filter(|turn| turn.id != context.turn.id)
        .flat_map(past_turn);
    std::iter::once(ChatMessage::System(system_prompt(context, skills)))
        .chain(history)
        .chain(std::iter::once(user(input_text(&context.turn.input))))
        .collect()
}

/// A past turn as the model reads it: the request, then the answer kept so
/// far. A notice was said by Jarvis itself: it is an answer alone.
fn past_turn(turn: &Turn) -> Vec<ChatMessage> {
    match &turn.input {
        UserInput::Notice { text, .. } => vec![assistant(text)],
        input if turn.output.is_empty() => vec![user(input_text(input))],
        input => vec![user(input_text(input)), assistant(&turn.output)],
    }
}

fn user(text: &str) -> ChatMessage {
    ChatMessage::User(vec![ToolContent::Text {
        text: text.to_owned(),
    }])
}

fn assistant(text: &str) -> ChatMessage {
    ChatMessage::Assistant {
        text: text.to_owned(),
        tool_calls: Vec::new(),
    }
}

/// What the user asked, as text.
pub(crate) fn input_text(input: &UserInput) -> &str {
    match input {
        UserInput::Text { text }
        | UserInput::Voice { text, .. }
        | UserInput::Action { text, .. }
        | UserInput::Notice { text, .. } => text,
    }
}

/// `YYYY-MM-DD HH:MM` in UTC, from milliseconds since the Unix epoch.
fn utc_datetime(ms: u64) -> String {
    let seconds = ms / 1000;
    let days = seconds / 86_400;
    let minutes_of_day = (seconds % 86_400) / 60;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}",
        minutes_of_day / 60,
        minutes_of_day % 60
    )
}

/// Year, month and day of a day count since 1970-01-01, proleptic
/// Gregorian calendar ([H. Hinnant, `civil_from_days`](https://howardhinnant.github.io/date_algorithms.html#civil_from_days)).
fn civil_from_days(days: u64) -> (u64, u64, u64) {
    let z = days + 719_468;
    let era = z / 146_097;
    let day_of_era = z % 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_utc_dates() {
        assert_eq!(utc_datetime(0), "1970-01-01 00:00");
        // 2000-02-29 12:34 UTC, a leap day.
        assert_eq!(utc_datetime(951_827_640_000), "2000-02-29 12:34");
        // 2026-12-04 08:30 UTC.
        assert_eq!(utc_datetime(1_796_373_000_000), "2026-12-04 08:30");
        // 2024-12-31 23:59 UTC, the end of a leap year.
        assert_eq!(utc_datetime(1_735_689_540_000), "2024-12-31 23:59");
    }
}
