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
    // No Markdown even with the voice cut: the HUD shows the answer as plain
    // text (it never renders HTML from the model), so `**` and `#` would
    // show as they are.
    let mut prompt = format!(
        "You are Jarvis, a voice assistant running locally on the user's computer ({os}).\n\
         Answer in {language}.\n\
         Your answers are read aloud, as in a conversation: give the answer first, in one or \
         two short sentences, and say more only when the user asks for it. Write plain spoken \
         sentences: no headings, no Markdown, no lists, no tables, no emoji, and no \
         abbreviations (write \"rendez-vous\", not \"RDV\").\n\
         Never announce what you are about to do (\"je vais regarder…\", \"let me check\"): \
         use the tools, then answer.\n\
         Use the tools when they help. When several tool calls form one plan, ask for them \
         in the same answer: the user sees and validates the plan at once.\n\
         When the user states a lasting preference (how they want to be called, how long the \
         answers should be), call memory.remember to keep it; never a one-off request.\n\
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
        messages.extend(past_turn(past));
        history_turns.push(messages.len() - before);
    }
    messages.push(user(input_text(&context.turn.input)));
    Ok(Conversation {
        messages,
        history_turns,
    })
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
    use super::budget::estimated_tokens;
    use jarvis_protocol::{
        ModelProfile, ModelProfileId, ProfileKind, SessionId, TurnId, TurnStatus,
    };

    use super::*;

    const PARIS: &str = "Europe/Paris";

    /// The spec's budget for the system prompt (§6.2).
    const MAX_TOKENS: usize = 2_000;

    /// A French turn in Paris; each test changes what it varies.
    fn context() -> TurnContext {
        let turn = Turn {
            id: TurnId::new("t1"),
            session_id: SessionId::new("s1"),
            input: UserInput::Text {
                text: "Quelle heure est-il ?".to_owned(),
            },
            lang: Lang::Fr,
            output: String::new(),
            status: TurnStatus::Running,
            tool_calls: Vec::new(),
            tool_results: Vec::new(),
            latency: None,
            started_at_ms: 0,
            ended_at_ms: None,
        };
        TurnContext {
            history: Vec::new(),
            turn,
            profile: ModelProfile {
                name: ModelProfileId::new("standard"),
                kind: ProfileKind::Standard,
                base_url: "http://127.0.0.1:8080".to_owned(),
                model: "model.gguf".to_owned(),
                mmproj: None,
                model_id: None,
                mmproj_id: None,
                model_path: None,
                ctx_size: 32_768,
                local: true,
            },
            extra_context: Vec::new(),
            now_ms: 1_796_373_000_000,
            time_zone: PARIS.to_owned(),
            os: "freebsd".to_owned(),
            thinking: false,
        }
    }

    /// The longest system prompt the core writes: the longest time zone name
    /// and system, each language, and every optional block present. What
    /// plugins add is not bounded by the core: one skill and one line of
    /// context stand for it.
    #[test]
    fn the_longest_system_prompt_stays_within_the_token_budget() {
        let mut context = context();
        context.time_zone = jiff::tz::db()
            .available()
            .map(|name| name.as_str().to_owned())
            .max_by_key(String::len)
            .unwrap();
        context.os = ["windows", "linux", "macos"]
            .into_iter()
            .max_by_key(|os| os.len())
            .unwrap()
            .to_owned();
        context.extra_context = vec!["Le presse-papiers contient une adresse.".to_owned()];
        let skills = [SkillEntry {
            name: "mails".to_owned(),
            summary: "Écrire un mail à un contact, avec son objet et son texte.".to_owned(),
        }];
        // As many recalled requests as the memory gives, each as long as
        // it keeps (four-byte characters fill its bytes as well as any).
        let memories: Vec<MemoryItem> = (0..crate::memory::RECALL_K)
            .map(|n| MemoryItem {
                id: jarvis_protocol::MemoryId::new(n.to_string()),
                kind: jarvis_protocol::MemoryKind::Request,
                content: "😀".repeat(jarvis_protocol::MEMORY_ITEM_MAX_BYTES / 4),
                source_session: None,
                created_at_ms: 0,
            })
            .collect();
        for lang in [Lang::Fr, Lang::En] {
            context.turn.lang = lang;
            let prompt = system_prompt(&context, &skills, &memories).unwrap();
            // The model's template writes the tools in the system prompt too:
            // the settings', memory's and plugins' tools count in its budget
            // (JAR-192, JAR-177, JAR-176).
            let memory = crate::memory_tool::spec();
            let plugins = crate::plugins_tool::spec();
            let tools: usize = crate::settings_tool::specs()
                .iter()
                .chain([&memory, &plugins])
                .map(|spec| estimated_tokens(&serde_json::to_string(spec).unwrap()))
                .sum();
            let tokens = estimated_tokens(&prompt) + tools;
            assert!(tokens <= MAX_TOKENS, "about {tokens} tokens:\n{prompt}");
        }
    }

    #[test]
    fn asks_for_short_spoken_answers_in_the_turn_language() {
        let mut context = context();
        let french = system_prompt(&context, &[], &[]).unwrap();
        assert!(french.contains("give the answer first"), "{french}");
        assert!(
            french.contains("Answer in French. Say \"tu\" to the user.\n"),
            "{french}"
        );
        context.turn.lang = Lang::En;
        let english = system_prompt(&context, &[], &[]).unwrap();
        assert!(english.contains("Answer in English.\n"), "{english}");
        assert!(!english.contains("\"tu\""), "{english}");
    }

    #[test]
    fn tells_the_model_to_keep_a_lasting_preference() {
        let prompt = system_prompt(&context(), &[], &[]).unwrap();
        assert!(
            prompt.contains(
                "When the user states a lasting preference (how they want to be called, how \
                 long the answers should be), call memory.remember to keep it; never a one-off \
                 request."
            ),
            "{prompt}"
        );
    }

    #[test]
    fn lists_the_skills_by_name_with_their_one_line_summary() {
        let skills = [
            SkillEntry {
                name: "mails".to_owned(),
                summary: "Écrire un mail à un contact.".to_owned(),
            },
            SkillEntry {
                name: "notes".to_owned(),
                summary: "Prendre des notes.".to_owned(),
            },
        ];
        let prompt = system_prompt(&context(), &skills, &[]).unwrap();
        assert!(
            prompt.contains(
                "Skills: call load_skill with a skill's name to read it before following it.\n"
            ),
            "{prompt}"
        );
        assert!(
            prompt.contains("- mails: Écrire un mail à un contact.\n- notes: Prendre des notes.\n"),
            "{prompt}"
        );
    }

    #[test]
    fn the_applications_context_follows_the_prompt() {
        let mut context = context();
        context.extra_context = vec![
            "Le presse-papiers contient une adresse.".to_owned(),
            "L'agenda est vide.".to_owned(),
        ];
        let prompt = system_prompt(&context, &[], &[]).unwrap();
        assert!(
            prompt.ends_with("Le presse-papiers contient une adresse.\nL'agenda est vide.\n"),
            "{prompt}"
        );
    }

    #[test]
    fn lists_the_recalled_requests_as_context_only() {
        let item = |content: &str| MemoryItem {
            id: jarvis_protocol::MemoryId::new(content),
            kind: jarvis_protocol::MemoryKind::Request,
            content: content.to_owned(),
            source_session: None,
            created_at_ms: 0,
        };
        let context = context();
        let none = system_prompt(&context, &[], &[]).unwrap();
        assert!(!none.contains(RECALLED), "{none}");
        let some =
            system_prompt(&context, &[], &[item("mets du jazz"), item("météo à Lyon")]).unwrap();
        assert!(
            some.contains(&format!("{RECALLED}- mets du jazz\n- météo à Lyon\n")),
            "{some}"
        );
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

    fn past(input: UserInput, output: &str) -> Vec<ChatMessage> {
        past_turn(&Turn {
            input,
            output: output.to_owned(),
            ..context().turn
        })
    }

    #[test]
    fn a_past_notice_is_an_answer_alone() {
        let messages = past(
            UserInput::Notice {
                plugin_id: None,
                text: "rappel".to_owned(),
            },
            "ignored",
        );
        assert_eq!(
            messages,
            [assistant("rappel")],
            "a notice was said by Jarvis itself"
        );
    }

    #[test]
    fn a_past_turn_without_an_answer_is_only_its_request() {
        assert_eq!(
            past(
                UserInput::Text {
                    text: "Bonjour".to_owned()
                },
                ""
            ),
            [user("Bonjour")]
        );
    }

    #[test]
    fn a_past_turn_with_an_answer_reads_both() {
        let messages = past(
            UserInput::Voice {
                text: "Quelle heure ?".to_owned(),
                lang: Lang::Fr,
            },
            "Neuf heures.",
        );
        assert_eq!(
            messages,
            [user("Quelle heure ?"), assistant("Neuf heures.")]
        );
    }

    #[test]
    fn input_text_reads_every_kind_of_request() {
        for (input, text) in [
            (
                UserInput::Text {
                    text: "a".to_owned(),
                },
                "a",
            ),
            (
                UserInput::Voice {
                    text: "b".to_owned(),
                    lang: Lang::Fr,
                },
                "b",
            ),
            (
                UserInput::Action {
                    text: "c".to_owned(),
                    plugin_id: jarvis_protocol::PluginId::new("jarvis.mail"),
                },
                "c",
            ),
            (
                UserInput::Notice {
                    plugin_id: None,
                    text: "d".to_owned(),
                },
                "d",
            ),
        ] {
            assert_eq!(input_text(&input), text);
        }
    }
}
