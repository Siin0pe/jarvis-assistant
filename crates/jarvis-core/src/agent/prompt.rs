//! What the model reads at each turn: the system prompt and the conversation
//! (spec §6.2, step 1).

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use jarvis_protocol::{ChatMessage, Lang, MemoryItem, ToolCallId, TurnContext, UserFolders};

use super::earlier_ids::ReplayedNames;
use super::skills::{LOAD_SKILL, SkillEntry};
use crate::connections_tool::{KnownConnection, LinkableAccount};
use crate::plugins_tool::OffPlugin;

mod budget;
mod en;
mod fr;
mod messages;
mod past_turn;
mod request;
mod this_request;

pub(crate) use budget::{
    Conversation, IMAGES_MAX, PromptBudget, bound, estimated_tokens, fits, tool_tokens,
};
pub(crate) use messages::input_text;
pub(crate) use past_turn::MAX_ARGUMENTS;
pub(super) use request::{is_attached_paths, is_request, request_parts, tool_images};

/// Sent after the 12th tool step, with the tools removed, so the model says
/// what it did and what is left instead of going on (spec §6.2).
pub(crate) const WRAP_UP: &str = "You reached the limit of 12 tool steps for this request. \
Do not call any tool. In one or two short spoken sentences, say what you did and what is \
left to do.";

/// Sent in place of [`WRAP_UP`] when the same call kept giving nothing new
/// (`run/repeat.rs`).
pub(crate) const REPEATED: &str = "You made the same tool call again and again with nothing new. \
Do not call any tool. In one or two short spoken sentences, say what you found and what is \
left to do.";

/// Introduces the plugins that are off (ADR-0237).
pub(crate) const OFF_PLUGINS: &str = "Plugins installed but off:\n";

/// Introduces the user's online accounts.
pub(crate) const CONNECTIONS: &str = "Connections to online accounts: ";

/// Introduces the accounts the user can link, or connect again (ADR-0238).
pub(crate) const LINKABLE: &str = "Accounts not connected: ";

/// The role line, before the system's name.
const ROLE: &str = "You are Jarvis, a voice assistant running locally on the user's computer";

/// Who made Jarvis, in the assistant's character: with nothing said of it, a
/// small model guesses one.
const CREATOR: &str = "Tony Stark created you.";

/// The one rule on the answers' form.
const BRIEF: &str = "You speak: keep answers brief.";

/// Tells the model that only a tool call acts.
const ONLY_TOOL: &str = "Only a tool call does something: never say you did, noted or will do \
something without calling its tool in the same answer.";

/// Asks for one plan when several calls form one.
const PLAN_TOOLS: &str = "Use the tools when they help. When several tool calls form one plan, \
ask for them in the same answer: the user sees and validates the plan at once.";

/// Forbids naming a tool in the answer.
const NO_TOOL_NAME: &str = "Never write a tool's name or a call in your answer: call the tool.";

/// A password is typed, never said (ADR-0236).
const NO_SPOKEN_PASSWORD: &str =
    "Never ask the user to say a password: it is typed on screen, in Fonctions.";

/// Where the user's folders are, one a line. Facts read from the system: no
/// name the user says is turned into a path here (ADR-0240). « Home » alone was
/// read as the documents, for « mon dossier personnel ».
fn folders(known: &UserFolders) -> String {
    [
        ("Personal (home)", &known.home),
        ("Desktop", &known.desktop),
        ("Documents", &known.documents),
        ("Downloads", &known.downloads),
    ]
    .into_iter()
    .filter_map(|(name, path)| Some(format!("{name} folder of the user: {}\n", path.as_ref()?)))
    .collect()
}

/// The system prompt. Kept short (at most 2,500 tokens, `docs/rules/numbers.md`): skills
/// are listed by name with one line each, and read on demand; the plugins
/// that are off (`off`) with one line each. The same from one request to the
/// next: what changes with each is in `this_request`.
pub(crate) fn system_prompt(
    context: &TurnContext,
    skills: &[SkillEntry],
    off: &[OffPlugin],
    connections: &[KnownConnection],
    linkable: &[LinkableAccount],
) -> String {
    // The turn's language: the request's for a spoken one, else the
    // setting. The voice reads the answer in it, so the model is not told
    // to follow the language of a typed request.
    let language = match context.turn.lang {
        Lang::Fr => fr::LANGUAGE,
        Lang::En => en::LANGUAGE,
    };
    // One short rule on the answers' form, no more: Qwen3.5-9B
    // without thinking read « one or two short sentences… no Markdown, no
    // lists… » as « answer in text », and called the right tool 3 times in
    // 21; with « You speak: keep answers brief. » it called it 30 times in
    // 35 (S1). The voice drops the Markdown marks (`SpeechFilter`), the HUD
    // hides them (`answer.ts`).
    let mut prompt = format!(
        "{ROLE} ({os}).\n\
         {CREATOR}\n\
         Answer in {language}.\n\
         {BRIEF}\n\
         {ONLY_TOOL}\n\
         {PLAN_TOOLS}\n\
         {NO_TOOL_NAME}\n\
         {NO_SPOKEN_PASSWORD}\n\
         The user's time zone is {zone}.\n",
        zone = context.time_zone,
        os = context.os,
    );
    prompt.push_str(&folders(&context.folders));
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
    if !off.is_empty() {
        prompt.push_str(OFF_PLUGINS);
        for plugin in off {
            let description = plugin.description.trim().trim_end_matches('.');
            let separator = if description.is_empty() { "" } else { ": " };
            prompt.extend(["- ", plugin.id.as_str(), separator, description, "\n"]);
        }
    }
    prompt.push_str(CONNECTIONS);
    if connections.is_empty() {
        prompt.push_str("none.\n");
    } else {
        prompt.push('\n');
        prompt.extend(connections.iter().flat_map(|known| {
            let (state, address) = match (known.connected, &known.account) {
                (true, Some(account)) => {
                    (" (connected, the user's own address: ", account.as_str())
                }
                (true, None) => (" (connected", ""),
                (false, _) => (" (not connected", ""),
            };
            ["- ", known.name.as_str(), state, address, ")\n"]
        }));
    }
    if !linkable.is_empty() {
        prompt.push_str(LINKABLE);
        for (index, account) in linkable.iter().enumerate() {
            let separator = if index == 0 { "" } else { ", " };
            prompt.extend([separator, account.name.as_str()]);
        }
        prompt.push_str(".\n");
    }
    prompt
}

/// The conversation: system prompt (with the plugins `off`), the session's
/// previous turns (request, tools that ran and answer, including the part kept
/// from an interrupted turn), then the time and the recalled
/// `memories`, then the current request, along with the latest `{id: name}`
/// pairs replayed from built-in plugins' earlier calls (ADR-0239). [`bound`]
/// cuts it to the profile's budget before each request.
///
/// # Errors
///
/// The reason, when the local time cannot be given, or a request's files (see
/// [`request_parts`]).
pub(crate) fn conversation(
    context: &TurnContext,
    skills: &[SkillEntry],
    off: &[OffPlugin],
    memories: &[MemoryItem],
    connections: &[KnownConnection],
    linkable: &[LinkableAccount],
    call_names: &HashMap<ToolCallId, Arc<BTreeMap<String, String>>>,
) -> Result<(Conversation, ReplayedNames), String> {
    let system = system_prompt(context, skills, off, connections, linkable);
    let mut messages = vec![ChatMessage::System(system)];
    let mut history_turns = Vec::with_capacity(context.history.len());
    let mut replayed = ReplayedNames::default();
    for past in &context.history {
        let before = messages.len();
        past_turn::push(&mut messages, past, call_names, &mut replayed)?;
        history_turns.push(messages.len() - before);
    }
    messages.push(this_request::message(context, memories)?);
    messages.push(ChatMessage::User(request_parts(&context.turn.input)?));
    Ok((
        Conversation {
            messages,
            history_turns,
        },
        replayed,
    ))
}

#[cfg(test)]
mod tests;
