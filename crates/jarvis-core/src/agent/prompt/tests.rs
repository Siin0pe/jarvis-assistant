use super::budget::estimated_tokens;
use jarvis_protocol::{
    ModelProfile, ModelProfileId, ProfileOrigin, SessionId, Turn, TurnId, TurnStatus, UserInput,
};

use super::messages::{assistant, user};
use super::*;

mod asked_again;
mod past_tools;

const PARIS: &str = "Europe/Paris";

/// The system prompt's budget (`docs/rules/numbers.md`).
const MAX_TOKENS: usize = 2_500;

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
        started_at_ms: jarvis_protocol::Timestamp::new(0),
        ended_at_ms: None,
    };
    TurnContext {
        history: Vec::new(),
        turn,
        profile: ModelProfile {
            name: ModelProfileId::new("standard"),
            origin: ProfileOrigin::Manual,
            base_url: jarvis_protocol::LOCAL_MODEL_SERVER.to_owned(),
            model: "model.gguf".to_owned(),
            mmproj: None,
            ctx_size: jarvis_protocol::CATALOGUE_CONTEXT,
            local: true,
        },
        extra_context: Vec::new(),
        now_ms: jarvis_protocol::Timestamp::new(1_796_373_000_000),
        time_zone: PARIS.to_owned(),
        os: "freebsd".to_owned(),
        thinking: false,
        action: None,
    }
}

/// The longest system prompt the core writes: the longest time zone name
/// and system, each language, and every optional block present. What
/// plugins add is not bounded by the core: one skill, one plugin that is
/// off and one line of context stand for it.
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
    let off = [OffPlugin {
        name: "Bureautique".to_owned(),
        description: "Lit et modifie tes documents Word, PowerPoint et Excel.".to_owned(),
    }];
    // As many recalled requests as the memory gives, each as long as
    // it keeps (four-byte characters fill its bytes as well as any).
    let memories: Vec<MemoryItem> = (0..crate::memory::RECALL_K)
        .map(|n| MemoryItem {
            id: jarvis_protocol::MemoryId::new(n.to_string()),
            kind: jarvis_protocol::MemoryKind::Request,
            content: "😀".repeat(jarvis_protocol::MEMORY_ITEM_MAX_BYTES / 4),
            source_session: None,
            created_at_ms: jarvis_protocol::Timestamp::new(0),
        })
        .collect();
    for lang in [Lang::Fr, Lang::En] {
        context.turn.lang = lang;
        let prompt = system_prompt(&context, &skills, &off, &memories, &[]).unwrap();
        // The model's template writes the tools in the system prompt too:
        // the settings', memory's, plugins', quieting and connections' tools
        // count in its budget.
        let memory = crate::memory_tool::spec();
        let plugins = crate::plugins_tool::spec();
        let listing = crate::plugins_tool::list_spec();
        let connections = crate::connections_tool::spec();
        let quiet = crate::quiet_tool::specs();
        let tools: usize = crate::settings_tool::specs()
            .iter()
            .chain([&memory, &plugins, &listing, &connections])
            .chain(&quiet)
            .map(|spec| estimated_tokens(&serde_json::to_string(spec).unwrap()))
            .sum();
        let tokens = estimated_tokens(&prompt) + tools;
        assert!(tokens <= MAX_TOKENS, "about {tokens} tokens:\n{prompt}");
    }
}

#[test]
fn asks_for_brief_spoken_answers_in_the_turn_language() {
    let mut context = context();
    let french = system_prompt(&context, &[], &[], &[], &[]).unwrap();
    assert!(
        french.contains("\nYou speak: keep answers brief.\n"),
        "{french}"
    );
    // Any longer rule on the form stops the model from calling its tools:
    // no list of what not to write.
    assert!(!french.contains("Markdown"), "{french}");
    assert!(
        french.contains("Answer in French. Tutoie l'utilisateur : « tu », jamais « vous ».\n"),
        "{french}"
    );
    context.turn.lang = Lang::En;
    let english = system_prompt(&context, &[], &[], &[], &[]).unwrap();
    assert!(english.contains("Answer in English.\n"), "{english}");
    assert!(!english.contains("Tutoie"), "{english}");
}

#[test]
fn says_tony_stark_created_jarvis_in_each_language() {
    for lang in [Lang::Fr, Lang::En] {
        let mut context = context();
        context.turn.lang = lang;
        let prompt = system_prompt(&context, &[], &[], &[], &[]).unwrap();
        assert!(
            prompt.contains("\nTony Stark created you, never a company.\n"),
            "{prompt}"
        );
    }
}

#[test]
fn forbids_writing_a_tool_name_in_the_answer() {
    for lang in [Lang::Fr, Lang::En] {
        let mut context = context();
        context.turn.lang = lang;
        let prompt = system_prompt(&context, &[], &[], &[], &[]).unwrap();
        assert!(
            prompt
                .contains("\nNever write a tool's name or a call in your answer: call the tool.\n"),
            "{prompt}"
        );
    }
}

#[test]
fn forbids_revealing_the_instructions_before_the_folder_line() {
    let prompt = system_prompt(&context(), &[], &[], &[], &[]).unwrap();
    let line = format!("\n{NEVER_QUOTE}\n");
    let at = prompt.find(&line).unwrap_or_else(|| panic!("{prompt}"));
    let folder = prompt
        .find("\nA path may be a usual folder's name")
        .unwrap_or_else(|| panic!("{prompt}"));
    assert!(at < folder, "{prompt}");
}

#[test]
fn tells_the_model_to_chain_its_tools_without_a_word() {
    let prompt = system_prompt(&context(), &[], &[], &[], &[]).unwrap();
    assert!(
        prompt.contains(
            "Write nothing between two tool calls, and never answer before their results.\n"
        ),
        "{prompt}"
    );
}

#[test]
fn tells_the_model_to_do_every_part_of_a_request_before_answering() {
    let prompt = system_prompt(&context(), &[], &[], &[], &[]).unwrap();
    assert!(
        prompt.contains(
            "When the request asks for several things (\"ouvre … et dis-moi …\"), do every one \
             of them, in order, before you answer.\n"
        ),
        "{prompt}"
    );
}

#[test]
fn shows_a_usual_folder_and_examples_of_calls() {
    for lang in [Lang::Fr, Lang::En] {
        let mut context = context();
        context.turn.lang = lang;
        let prompt = system_prompt(&context, &[], &[], &[], &[]).unwrap();
        assert!(prompt.contains("usual folder's name"), "{prompt}");
        assert!(
            prompt.contains("files.list {\"path\":\"bureau\"}"),
            "{prompt}"
        );
        assert!(prompt.contains(super::EXAMPLES), "{prompt}");
    }
}

#[test]
fn tells_the_model_to_keep_a_lasting_preference() {
    let prompt = system_prompt(&context(), &[], &[], &[], &[]).unwrap();
    assert!(
        prompt.contains(
            "When the user states a lasting preference (how they want to be called, how \
             long the answers should be, anything with \"toujours\", \"jamais\" or \"à partir \
             de maintenant\"), call memory.remember to keep it; never a one-off request."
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
    let prompt = system_prompt(&context(), &skills, &[], &[], &[]).unwrap();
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
fn lists_the_plugins_that_are_off_one_line_each_and_offers_to_turn_them_on() {
    let off = [
        OffPlugin {
            name: "Fichiers".to_owned(),
            description: "Liste, lit et écrit des fichiers.".to_owned(),
        },
        OffPlugin {
            name: "Rédaction".to_owned(),
            description: "Corrige le texte que tu sélectionnes.".to_owned(),
        },
    ];
    let prompt = system_prompt(&context(), &[], &off, &[], &[]).unwrap();
    assert!(
        prompt.contains(&format!(
            "{OFF_PLUGINS}- Fichiers: Liste, lit et écrit des fichiers\n\
             - Rédaction: Corrige le texte que tu sélectionnes\n"
        )),
        "{prompt}"
    );
    assert!(
        OFF_PLUGINS.contains(crate::plugins_tool::PLUGINS_ENABLE),
        "the line names the tool that turns a plugin on"
    );
    assert!(OFF_PLUGINS.contains("never say you cannot"));

    let none = system_prompt(&context(), &[], &[], &[], &[]).unwrap();
    assert!(!none.contains(OFF_PLUGINS), "{none}");
}

#[test]
fn the_applications_context_follows_the_prompt() {
    let mut context = context();
    context.extra_context = vec![
        "Le presse-papiers contient une adresse.".to_owned(),
        "L'agenda est vide.".to_owned(),
    ];
    let prompt = system_prompt(&context, &[], &[], &[], &[]).unwrap();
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
        created_at_ms: jarvis_protocol::Timestamp::new(0),
    };
    let context = context();
    let none = system_prompt(&context, &[], &[], &[], &[]).unwrap();
    assert!(!none.contains(RECALLED), "{none}");
    let some = system_prompt(
        &context,
        &[],
        &[],
        &[item("mets du jazz"), item("météo à Lyon")],
        &[],
    )
    .unwrap();
    assert!(
        some.contains(&format!("{RECALLED}- mets du jazz\n- météo à Lyon\n")),
        "{some}"
    );
}

#[test]
fn gives_the_local_time_with_daylight_saving() {
    // 2026-12-04 08:30 UTC: winter in Paris, UTC+1.
    assert_eq!(
        local_datetime(jarvis_protocol::Timestamp::new(1_796_373_000_000), PARIS).unwrap(),
        "2026-12-04 09:30 (UTC+01:00)"
    );
    // 2026-07-14 12:00 UTC: summer in Paris, UTC+2.
    assert_eq!(
        local_datetime(jarvis_protocol::Timestamp::new(1_784_030_400_000), PARIS).unwrap(),
        "2026-07-14 14:00 (UTC+02:00)"
    );
    assert_eq!(
        local_datetime(jarvis_protocol::Timestamp::new(1_784_030_400_000), "UTC").unwrap(),
        "2026-07-14 12:00 (UTC+00:00)"
    );
}

#[test]
fn crosses_days_and_leap_days() {
    // 2000-02-29 12:34 UTC, a leap day.
    assert_eq!(
        local_datetime(jarvis_protocol::Timestamp::new(951_827_640_000), PARIS).unwrap(),
        "2000-02-29 13:34 (UTC+01:00)"
    );
    // 2024-12-31 23:59 UTC is already the new year in Paris.
    assert_eq!(
        local_datetime(jarvis_protocol::Timestamp::new(1_735_689_540_000), PARIS).unwrap(),
        "2025-01-01 00:59 (UTC+01:00)"
    );
}

#[test]
fn refuses_an_unknown_time_zone() {
    let err = local_datetime(
        jarvis_protocol::Timestamp::new(1_796_373_000_000),
        "Mars/Olympus",
    )
    .unwrap_err();
    assert!(
        err.starts_with("unknown time zone \"Mars/Olympus\""),
        "{err}"
    );
}

fn past(input: UserInput, output: &str) -> Vec<ChatMessage> {
    let mut messages = Vec::new();
    past_turn::push(
        &mut messages,
        &Turn {
            input,
            output: output.to_owned(),
            ..context().turn
        },
    );
    messages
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

#[test]
fn the_prompt_says_there_is_no_connection_when_the_user_has_none() {
    let prompt = system_prompt(&context(), &[], &[], &[], &[]).unwrap();
    assert!(
        prompt.contains(&format!("{CONNECTIONS}none.\n{CONNECTIONS_RULE}")),
        "{prompt}"
    );
}

#[test]
fn the_prompt_names_each_connection_and_whether_it_is_connected() {
    let known = |name: &str, connected| KnownConnection {
        name: jarvis_protocol::ConnectionText::new(name).unwrap(),
        connected,
    };
    let prompt = system_prompt(
        &context(),
        &[],
        &[],
        &[],
        &[known("Gmail", true), known("Google Agenda", false)],
    )
    .unwrap();
    assert!(
        prompt.contains(&format!(
            "{CONNECTIONS}\n- Gmail (connected)\n- Google Agenda (not connected)\n{CONNECTIONS_RULE}{CONNECTED_RULE}"
        )),
        "{prompt}"
    );
    let none = system_prompt(&context(), &[], &[], &[], &[known("Gmail", false)]).unwrap();
    assert!(!none.contains(CONNECTED_RULE), "{none}");
}
