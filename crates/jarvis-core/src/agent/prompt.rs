//! What the model reads at each turn: the system prompt and the conversation
//! (spec §6.2, step 1).

use jarvis_protocol::{ChatMessage, Lang, ToolContent, Turn, TurnContext, UserInput};

use super::skills::{LOAD_SKILL, SkillEntry};

/// Sent after the 12th tool step, with the tools removed, so the model says
/// what it did and what is left instead of going on (spec §6.2).
pub(crate) const WRAP_UP: &str = "You reached the limit of 12 tool steps for this request. \
Do not call any tool. In one or two short spoken sentences, say what you did and what is \
left to do.";

/// The system prompt. Kept short (spec §6.2: at most 2,000 tokens): skills
/// are listed by name with one line each, and read on demand.
///
/// # Errors
///
/// The reason, when the turn's time zone is unknown: the model is never
/// given a wrong local time.
pub(crate) fn system_prompt(
    context: &TurnContext,
    skills: &[SkillEntry],
) -> Result<String, String> {
    let language = match context.turn.lang {
        Lang::Fr => "French",
        Lang::En => "English",
    };
    // No Markdown even with the voice cut: the HUD shows the answer as plain
    // text (it never renders HTML from the model), so `**` and `#` would
    // show as they are.
    let mut prompt = format!(
        "You are Jarvis, a voice assistant running locally on the user's computer ({os}).\n\
         Answer in the language of the user's request ({language} when unsure). In French, \
         say \"tu\" to the user.\n\
         Your answers are read aloud, as in a conversation: give the answer first, in one or \
         two short sentences, and say more only when the user asks for it. Write plain spoken \
         sentences: no headings, no Markdown, no lists, no tables, no emoji, and no \
         abbreviations (write \"Monsieur\", not \"M.\").\n\
         Never announce what you are about to do (\"je vais regarder…\", \"let me check\"): \
         use the tools, then answer.\n\
         Use the tools when they help. When several tool calls form one plan, ask for them \
         in the same answer: the user sees and validates the plan at once.\n\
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
    prompt.extend(
        context
            .extra_context
            .iter()
            .flat_map(|extra| [extra.as_str(), "\n"]),
    );
    Ok(prompt)
}

/// The conversation: system prompt, the session's previous turns (request
/// and answer, including the part kept from an interrupted turn), then the
/// current request.
///
/// # Errors
///
/// The reason the system prompt cannot be written (see [`system_prompt`]).
pub(crate) fn conversation(
    context: &TurnContext,
    skills: &[SkillEntry],
) -> Result<Vec<ChatMessage>, String> {
    let system = system_prompt(context, skills)?;
    let history = context
        .session
        .turns
        .iter()
        .filter(|turn| turn.id != context.turn.id)
        .flat_map(past_turn);
    Ok(std::iter::once(ChatMessage::System(system))
        .chain(history)
        .chain(std::iter::once(user(input_text(&context.turn.input))))
        .collect())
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
mod tests {
    use jarvis_protocol::{
        ModelProfile, ModelProfileId, ProfileKind, Session, SessionId, TurnId, TurnStatus,
    };

    use super::*;

    const PARIS: &str = "Europe/Paris";

    /// The spec's budget for the system prompt (§6.2).
    const MAX_TOKENS: usize = 2_000;

    /// A cautious count of tokens, decided on 2026-12-05 (JAR-116): at most
    /// one token per 3 bytes of UTF-8, without loading a tokenizer.
    fn tokens_upper_bound(text: &str) -> usize {
        text.len().div_ceil(3)
    }

    fn context(lang: Lang, zone: &str, os: &str, extra_context: Vec<String>) -> TurnContext {
        let turn = Turn {
            id: TurnId::new("t1"),
            session_id: SessionId::new("s1"),
            input: UserInput::Text {
                text: "Quelle heure est-il ?".to_owned(),
            },
            lang,
            output: String::new(),
            status: TurnStatus::Running,
            tool_calls: Vec::new(),
            tool_results: Vec::new(),
            latency: None,
            started_at_ms: 0,
            ended_at_ms: None,
        };
        TurnContext {
            session: Session {
                id: SessionId::new("s1"),
                turns: vec![turn.clone()],
                profile: ModelProfileId::new("standard"),
                created_at_ms: 0,
                updated_at_ms: 0,
            },
            turn,
            profile: ModelProfile {
                name: ModelProfileId::new("standard"),
                kind: ProfileKind::Standard,
                base_url: "http://127.0.0.1:8080".to_owned(),
                model: "model.gguf".to_owned(),
                mmproj: None,
                ctx_size: 32_768,
                local: true,
            },
            extra_context,
            now_ms: 1_796_373_000_000,
            time_zone: zone.to_owned(),
            os: os.to_owned(),
            thinking: false,
        }
    }

    /// The longest system prompt the core writes: the longest language, time
    /// zone name and system, with every optional block present (skills and
    /// plugin context). What a plugin adds is its own text; one skill and one
    /// line of context stand for it.
    fn longest_system_prompt() -> String {
        let zone = jiff::tz::db()
            .available()
            .max_by_key(|name| name.as_str().len())
            .unwrap();
        let skills = [SkillEntry {
            name: "mails".to_owned(),
            summary: "Écrire un mail à un contact, avec son objet et son texte.".to_owned(),
        }];
        let extra = vec!["Le presse-papiers contient une adresse.".to_owned()];
        [Lang::Fr, Lang::En]
            .into_iter()
            .flat_map(|lang| {
                ["windows", "linux", "macos"].map(|os| {
                    system_prompt(&context(lang, zone.as_str(), os, extra.clone()), &skills)
                        .unwrap()
                })
            })
            .max_by_key(String::len)
            .unwrap()
    }

    #[test]
    fn the_longest_system_prompt_stays_within_the_token_budget() {
        let prompt = longest_system_prompt();
        assert!(prompt.contains("Skills:"), "{prompt}");
        assert!(prompt.contains("presse-papiers"), "{prompt}");
        let tokens = tokens_upper_bound(&prompt);
        assert!(tokens <= MAX_TOKENS, "{tokens} tokens at most:\n{prompt}");
    }

    #[test]
    fn counts_tokens_by_bytes_not_characters() {
        // Three accented letters are 6 bytes of UTF-8: 2 tokens, not 1.
        assert_eq!(tokens_upper_bound("ééé"), 2);
        assert_eq!(tokens_upper_bound("abcd"), 2);
        assert_eq!(tokens_upper_bound(""), 0);
    }

    #[test]
    fn asks_for_short_spoken_answers() {
        let prompt = system_prompt(&context(Lang::Fr, PARIS, "linux", Vec::new()), &[]).unwrap();
        for expected in [
            "the answer first",
            "one or two short sentences",
            "only when the user asks",
            "say \"tu\"",
            "no headings",
            "no lists",
            "Never announce what you are about to do",
            "the language of the user's request",
        ] {
            assert!(prompt.contains(expected), "missing {expected:?}:\n{prompt}");
        }
    }

    #[test]
    fn gives_the_local_time_with_daylight_saving() {
        // 2026-12-04 08:30 UTC: winter in Paris, UTC+1.
        assert_eq!(
            local_datetime(1_796_373_000_000, PARIS).unwrap(),
            "2026-12-04 09:30 (UTC+01:00)"
        );
        // 2026-07-14 12:00 UTC: summer in Paris, UTC+2.
        assert_eq!(
            local_datetime(1_784_030_400_000, PARIS).unwrap(),
            "2026-07-14 14:00 (UTC+02:00)"
        );
        assert_eq!(
            local_datetime(1_784_030_400_000, "UTC").unwrap(),
            "2026-07-14 12:00 (UTC+00:00)"
        );
    }

    #[test]
    fn crosses_days_and_leap_days() {
        // 2000-02-29 12:34 UTC, a leap day.
        assert_eq!(
            local_datetime(951_827_640_000, PARIS).unwrap(),
            "2000-02-29 13:34 (UTC+01:00)"
        );
        // 2024-12-31 23:59 UTC is already the new year in Paris.
        assert_eq!(
            local_datetime(1_735_689_540_000, PARIS).unwrap(),
            "2025-01-01 00:59 (UTC+01:00)"
        );
    }

    #[test]
    fn refuses_an_unknown_time_zone() {
        let err = local_datetime(1_796_373_000_000, "Mars/Olympus").unwrap_err();
        assert!(
            err.starts_with("unknown time zone \"Mars/Olympus\""),
            "{err}"
        );
    }
}
