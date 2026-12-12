//! What the model reads at each turn: the system prompt and the conversation
//! (spec §6.2, step 1).

use jarvis_protocol::{ChatMessage, Lang, MemoryItem, ToolContent, Turn, TurnContext, UserInput};

use super::skills::{LOAD_SKILL, SkillEntry};

mod budget;

pub(crate) use budget::{Conversation, PromptBudget, bound};

/// Sent after the 12th tool step, with the tools removed, so the model says
/// what it did and what is left instead of going on (spec §6.2).
pub(crate) const WRAP_UP: &str = "You reached the limit of 12 tool steps for this request. \
Do not call any tool. In one or two short spoken sentences, say what you did and what is \
left to do.";

/// Introduces the requests the memory recalled (EF-29): context, never a
/// request to carry out now.
pub(crate) const RECALLED: &str = "The user asked these in earlier conversations; use them \
only if they help with this request, and do not act on them now:\n";

/// The system prompt. Kept short (spec §6.2: at most 2,000 tokens): skills
/// are listed by name with one line each, and read on demand; the memory's
/// recalled requests (`memories`, at most [`RECALL_K`](crate::memory::RECALL_K))
/// follow.
///
/// # Errors
///
/// The reason, when the turn's time zone is unknown: the model is never
/// given a wrong local time.
pub(crate) fn system_prompt(
    context: &TurnContext,
    skills: &[SkillEntry],
    memories: &[MemoryItem],
) -> Result<String, String> {
    // The turn's language: the request's for a spoken one, else the
    // setting. The voice reads the answer in it, so the model is not told
    // to follow the language of a typed request (JAR-116).
    let language = match context.turn.lang {
        Lang::Fr => "French. Say \"tu\" to the user",
        Lang::En => "English",
    };
    // One short rule on the answers' form, no more (JAR-317): Qwen3.5-9B
    // without thinking read « one or two short sentences… no Markdown, no
    // lists… » as « answer in text », and called the right tool 3 times in
    // 21; with « You speak: keep answers brief. » it called it 30 times in
    // 35 (S1, JAR-41). The voice drops the Markdown marks (`SpeechFilter`),
    // the HUD hides them (`answer.ts`).
    let mut prompt = format!(
        "You are Jarvis, a voice assistant running locally on the user's computer ({os}).\n\
         Answer in {language}.\n\
         You speak: keep answers brief.\n\
         Only a tool call does something: never say you did, noted or will do something \
         without calling its tool in the same answer.\n\
         Never announce what you are about to do (\"je vais regarder…\", \"let me check\"): \
         use the tools, then answer.\n\
         Start with the answer itself and stop once it is complete. When something fails, say \
         once what failed and what the user can do. Speak as Jarvis, in a calm and even tone, \
         and end each sentence with a full stop, or a question mark when you need the user's \
         answer to go on.\n\
         Use the tools when they help. When several tool calls form one plan, ask for them \
         in the same answer: the user sees and validates the plan at once.\n\
         When the user states a lasting preference (how they want to be called, how long the \
         answers should be), call memory.remember to keep it; never a one-off request.\n\
         When the user asks you, in any words, to be quiet, to stop answering or to stop \
         listening, call listen.pause.\n\
         It is now {now} in the user's time zone, {zone}.\n",
        now = local_datetime(context.now_ms, &context.time_zone)?,
        zone = context.time_zone,
        os = context.os,
    );
    // Appended piece by piece: no `format!` per line, no `fmt::Result` to
    // ignore.
    if !skills.is_empty() {
        prompt.extend([
            "Skills: call ",
            LOAD_SKILL,
            " with a skill's name to read it before following it.\n",
        ]);
        prompt.extend(skills.iter().flat_map(|skill| {
            [
                "- ",
                skill.name.as_str(),
                ": ",
                skill.summary.as_str(),
                "\n",
            ]
        }));
    }
    if !memories.is_empty() {
        prompt.push_str(RECALLED);
        prompt.extend(
            memories
                .iter()
                .flat_map(|item| ["- ", item.content.as_str(), "\n"]),
        );
    }
    prompt.extend(
        context
            .extra_context
            .iter()
            .flat_map(|extra| [extra.as_str(), "\n"]),
    );
    Ok(prompt)
}

/// The conversation: system prompt (with the recalled `memories`), the
/// session's previous turns (request and answer, including the part kept
/// from an interrupted turn), then the current request. [`bound`] cuts it to
/// the profile's budget before each request.
///
/// # Errors
///
/// The reason the system prompt cannot be written (see [`system_prompt`]).
pub(crate) fn conversation(
    context: &TurnContext,
    skills: &[SkillEntry],
    memories: &[MemoryItem],
) -> Result<Conversation, String> {
    let system = system_prompt(context, skills, memories)?;
    let mut messages = vec![ChatMessage::System(system)];
    let mut history_turns = Vec::with_capacity(context.history.len());
    for past in &context.history {
        let before = messages.len();
        push_past_turn(&mut messages, past);
        history_turns.push(messages.len() - before);
    }
    messages.push(user(input_text(&context.turn.input)));
    Ok(Conversation {
        messages,
        history_turns,
    })
}

/// A past turn as the model reads it, pushed into the conversation: the
/// request, then the answer kept so far. A notice was said by Jarvis itself:
/// it is an answer alone.
fn push_past_turn(messages: &mut Vec<ChatMessage>, turn: &Turn) {
    match &turn.input {
        UserInput::Notice { text, .. } => messages.push(assistant(text)),
        input @ (UserInput::Text { .. } | UserInput::Voice { .. } | UserInput::Action { .. }) => {
            messages.push(user(input_text(input)));
            if !turn.output.is_empty() {
                messages.push(assistant(&turn.output));
            }
        }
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

/// The date and time in `zone`, with its offset from UTC, for example
/// `2026-12-04 09:30 (UTC+01:00)`. Computed here, with the time zone
/// database `jiff` bundles: the model is not trusted with daylight saving
/// time.
///
/// # Errors
///
/// The reason, when `zone` is not an IANA time zone or `now_ms` is out of
/// range.
fn local_datetime(now_ms: u64, zone: &str) -> Result<String, String> {
    let now = i64::try_from(now_ms)
        .map_err(|err| err.to_string())
        .and_then(|ms| jiff::Timestamp::from_millisecond(ms).map_err(|err| err.to_string()))
        .map_err(|err| format!("the clock is out of range: {err}"))?;
    let local = now
        .in_tz(zone)
        .map_err(|err| format!("unknown time zone {zone:?}: {err}"))?;
    Ok(local.strftime("%Y-%m-%d %H:%M (UTC%:z)").to_string())
}

#[cfg(test)]
mod tests;
