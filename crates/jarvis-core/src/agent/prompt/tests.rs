use super::budget::estimated_tokens;
use jarvis_protocol::{
    ModelProfile, ModelProfileId, ProfileOrigin, SessionId, Turn, TurnId, TurnStatus, UserFolders,
    UserInput,
};

use super::messages::{assistant, text_part};
use super::{
    Arc, BTreeMap, CONNECTIONS, ChatMessage, HashMap, KnownConnection, LINKABLE, Lang,
    LinkableAccount, MemoryItem, OFF_PLUGINS, OffPlugin, ReplayedNames, SkillEntry, TurnContext,
    conversation, input_text, is_attached_paths, past_turn, system_prompt, this_request,
};
use connections::every_account;

mod attached;
mod connections;
mod past_tools;

pub(super) const PARIS: &str = "Europe/Paris";

/// The system prompt's budget (`docs/rules/numbers.md`).
const MAX_TOKENS: usize = 2_500;

/// A request with no file, as the model reads it.
fn user(text: &str) -> ChatMessage {
    ChatMessage::User(vec![text_part(text)])
}

/// A French turn in Paris; each test changes what it varies.
pub(super) fn context() -> TurnContext {
    let turn = Turn {
        id: TurnId::new("t1"),
        session_id: SessionId::new("s1"),
        input: UserInput::Text {
            attachments: None,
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
        folders: Arc::default(),
        thinking: false,
        tool_search: true,
        action: None,
    }
}

#[test]
fn the_users_folders_are_told_as_the_system_gives_them() {
    let mut context = context();
    context.folders = Arc::new(UserFolders {
        home: Some(r"C:\Users\me".to_owned()),
        desktop: Some(r"D:\OneDrive\Bureau".to_owned()),
        documents: None,
        downloads: None,
    });
    let prompt = system_prompt(&context, &[], &[], &[], &[]);
    assert!(
        prompt.contains(
            "\nPersonal (home) folder of the user: C:\\Users\\me\n\
             Desktop folder of the user: D:\\OneDrive\\Bureau\n"
        ),
        "{prompt}"
    );
    // One the system does not know is never made up.
    assert!(!prompt.contains("Documents folder"), "{prompt}");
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
    // 260 characters, the longest path Windows takes by default.
    let longest = || Some(r"C:\Users\".to_owned() + &"dossier-long\\".repeat(20));
    context.folders = Arc::new(UserFolders {
        home: longest(),
        desktop: longest(),
        documents: longest(),
        downloads: longest(),
    });
    context.extra_context = vec!["Le presse-papiers contient une adresse.".to_owned()];
    let skills = [SkillEntry {
        name: "mails".to_owned(),
        summary: "Écrire un mail à un contact, avec son objet et son texte.".to_owned(),
    }];
    let off = [OffPlugin {
        id: "jarvis.office".to_owned(),
        description: "Lit et modifie tes documents Word, PowerPoint et Excel.".to_owned(),
    }];
    // As many recalled preferences as the memory gives, each as long as
    // it keeps (four-byte characters fill its bytes as well as any).
    let memories: Vec<MemoryItem> = (0..crate::memory::RECALL_K)
        .map(|n| MemoryItem {
            id: jarvis_protocol::MemoryId::new(n.to_string()),
            kind: jarvis_protocol::MemoryKind::Preference,
            content: "😀".repeat(jarvis_protocol::MEMORY_ITEM_MAX_BYTES / 4),
            task: None,
            source_session: None,
            created_at_ms: jarvis_protocol::Timestamp::new(0),
        })
        .collect();
    // Or as many procedures, each with the longest task name, which its
    // steps share the item's bytes with.
    let task = "é".repeat(crate::memory::TASK_MAX_CHARS);
    let steps = "😀".repeat((jarvis_protocol::MEMORY_ITEM_MAX_BYTES - task.len()) / 4);
    let procedures: Vec<MemoryItem> = memories
        .iter()
        .map(|item| MemoryItem {
            kind: jarvis_protocol::MemoryKind::Procedure,
            content: steps.clone(),
            task: Some(task.clone()),
            ..item.clone()
        })
        .collect();
    for lang in [Lang::Fr, Lang::En] {
        context.turn.lang = lang;
        let prompt = system_prompt(&context, &skills, &off, &[], &every_account());
        // The model's template writes the tools in the system prompt too:
        // the settings', memory's, plugins', quieting and connections' tools
        // count in its budget.
        let memory = crate::memory_tool::spec();
        let plugins = crate::plugins_tool::spec();
        let listing = crate::plugins_tool::list_spec();
        let connections = crate::connections_tool::spec();
        let finding = crate::connections_tool::find_spec();
        let account_ids: Vec<_> = every_account()
            .iter()
            .map(|account| account.id.clone())
            .collect();
        let accounts = crate::account_tool::spec(&account_ids);
        let quiet = crate::quiet_tool::specs();
        let tools: usize = crate::settings_tool::specs()
            .iter()
            .chain([
                &memory,
                &plugins,
                &listing,
                &connections,
                &finding,
                &accounts,
            ])
            .chain(&quiet)
            .map(|spec| estimated_tokens(&serde_json::to_string(spec).unwrap()))
            .sum();
        // Beside it, what the core adds to the request itself.
        for memories in [&memories, &procedures] {
            let ChatMessage::Context(told) = this_request::message(&context, memories).unwrap()
            else {
                panic!("not a context");
            };
            let tokens = estimated_tokens(&prompt) + estimated_tokens(&told) + tools;
            assert!(tokens <= MAX_TOKENS, "about {tokens} tokens:\n{prompt}");
        }
    }
}

#[test]
fn asks_for_brief_spoken_answers_in_the_turn_language() {
    let mut context = context();
    let french = system_prompt(&context, &[], &[], &[], &[]);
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
    let english = system_prompt(&context, &[], &[], &[], &[]);
    assert!(english.contains("Answer in English.\n"), "{english}");
    assert!(!english.contains("Tutoie"), "{english}");
}

#[test]
fn says_tony_stark_created_jarvis_in_each_language() {
    for lang in [Lang::Fr, Lang::En] {
        let mut context = context();
        context.turn.lang = lang;
        let prompt = system_prompt(&context, &[], &[], &[], &[]);
        assert!(prompt.contains("\nTony Stark created you.\n"), "{prompt}");
    }
}

#[test]
fn forbids_writing_a_tool_name_in_the_answer() {
    for lang in [Lang::Fr, Lang::En] {
        let mut context = context();
        context.turn.lang = lang;
        let prompt = system_prompt(&context, &[], &[], &[], &[]);
        assert!(
            prompt
                .contains("\nNever write a tool's name or a call in your answer: call the tool.\n"),
            "{prompt}"
        );
    }
}

#[test]
fn tells_the_model_that_only_a_tool_call_acts() {
    let prompt = system_prompt(&context(), &[], &[], &[], &[]);
    assert!(
        prompt.contains(
            "\nOnly a tool call does something: never say you did, noted or will do something \
             without calling its tool in the same answer.\n"
        ),
        "{prompt}"
    );
}

/// Who Jarvis is, the language, the time zone, the state and the general
/// rules: the whole prompt, so that a line added to it is seen.
#[test]
fn the_prompt_of_a_bare_turn_is_these_lines() {
    assert_eq!(
        system_prompt(&context(), &[], &[], &[], &[]),
        "You are Jarvis, a voice assistant running locally on the user's computer (freebsd).\n\
         Tony Stark created you.\n\
         Answer in French. Tutoie l'utilisateur : « tu », jamais « vous ».\n\
         You speak: keep answers brief.\n\
         Only a tool call does something: never say you did, noted or will do something without \
         calling its tool in the same answer.\n\
         Use the tools when they help. When several tool calls form one plan, ask for them in the \
         same answer: the user sees and validates the plan at once.\n\
         Never write a tool's name or a call in your answer: call the tool.\n\
         Never ask the user to say a password: it is typed on screen, in Fonctions.\n\
         The user's time zone is Europe/Paris.\n\
         Connections to online accounts: none.\n"
    );
}

#[test]
fn names_no_usual_folder_for_a_path() {
    for lang in [Lang::Fr, Lang::En] {
        let mut context = context();
        context.turn.lang = lang;
        let prompt = system_prompt(&context, &[], &[], &[], &[]);
        for word in ["usual folder", "bureau", "téléchargements"] {
            assert!(!prompt.contains(word), "{word} in prompt:\n{prompt}");
        }
    }
}

#[test]
fn names_no_example_tool_or_service_whether_plugins_are_on_or_off() {
    let off = [OffPlugin {
        id: "jarvis.files".to_owned(),
        description: "Liste et lit les fichiers.".to_owned(),
    }];
    for plugins in [&[][..], &off[..]] {
        for lang in [Lang::Fr, Lang::En] {
            let mut context = context();
            context.turn.lang = lang;
            let prompt = system_prompt(&context, &[], plugins, &[], &[]);
            for word in [
                "files.list",
                "system.disks",
                "mail",
                "agenda",
                "Drive",
                "quels fichiers",
                "combien de place",
                "ouvre",
            ] {
                assert!(!prompt.contains(word), "{word} in prompt:\n{prompt}");
            }
        }
    }
    let prompt = system_prompt(&context(), &[], &[], &[], &every_account());
    for word in ["mails, agenda", "Drive files", "(mails"] {
        assert!(!prompt.contains(word), "{word} in prompt:\n{prompt}");
    }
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
    let prompt = system_prompt(&context(), &skills, &[], &[], &[]);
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
fn lists_the_plugins_that_are_off_one_line_each() {
    let off = [
        OffPlugin {
            id: "jarvis.files".to_owned(),
            description: "Liste, lit et écrit des fichiers.".to_owned(),
        },
        OffPlugin {
            id: "jarvis.writing".to_owned(),
            description: "Corrige le texte que tu sélectionnes.".to_owned(),
        },
    ];
    let prompt = system_prompt(&context(), &[], &off, &[], &[]);
    assert!(
        prompt.contains(&format!(
            "{OFF_PLUGINS}- jarvis.files: Liste, lit et écrit des fichiers\n\
             - jarvis.writing: Corrige le texte que tu sélectionnes\n"
        )),
        "{prompt}"
    );
    let none = system_prompt(&context(), &[], &[], &[], &[]);
    assert!(!none.contains(OFF_PLUGINS), "{none}");
}

fn past(input: UserInput, output: &str) -> Vec<ChatMessage> {
    let mut messages = Vec::new();
    let mut replayed = ReplayedNames::default();
    past_turn::push(
        &mut messages,
        &Turn {
            input,
            output: output.to_owned(),
            ..context().turn
        },
        &HashMap::new(),
        &mut replayed,
    )
    .unwrap();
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
                attachments: None,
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

/// The numbers of a request, of this turn or of an earlier one, reach the model
/// as the user wrote them.
#[test]
fn a_request_reaches_the_model_as_it_was_said() {
    let earlier = "Note 10.000 € et 3.500 pour Alex.";
    let now = "Convertis 2,500 kilos en grammes.";
    let typed = |text: &str| UserInput::Text {
        attachments: None,
        text: text.to_owned(),
    };
    for lang in [Lang::Fr, Lang::En] {
        let mut context = context();
        context.turn.lang = lang;
        context.history = vec![Arc::new(Turn {
            input: typed(earlier),
            ..context.turn.clone()
        })];
        context.turn.input = typed(now);

        let (read, _) = conversation(&context, &[], &[], &[], &[], &[], &HashMap::new()).unwrap();

        let said: Vec<_> = read
            .messages
            .iter()
            .filter(|message| matches!(message, ChatMessage::User(_)))
            .collect();
        assert_eq!(said, [&user(earlier), &user(now)]);
    }
}

#[test]
fn input_text_reads_every_kind_of_request() {
    for (input, text) in [
        (
            UserInput::Text {
                attachments: None,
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

/// The model server reads again all that follows the first difference: two
/// requests a minute apart start the same, up to the last request's own
/// context (JAR-637).
#[test]
fn a_later_minute_and_other_memories_change_nothing_before_the_request() {
    let mut context = context();
    let past = Turn {
        output: "Il est midi.".to_owned(),
        ..context.turn.clone()
    };
    context.history = vec![std::sync::Arc::new(past)];
    let memory = MemoryItem {
        id: jarvis_protocol::MemoryId::new("m1"),
        kind: jarvis_protocol::MemoryKind::Request,
        content: "mets du jazz".to_owned(),
        task: None,
        source_session: None,
        created_at_ms: jarvis_protocol::Timestamp::new(0),
    };
    let (now, _) = conversation(&context, &[], &[], &[], &[], &[], &HashMap::new()).unwrap();
    context.now_ms = jarvis_protocol::Timestamp::new(context.now_ms.get() + 60_000);
    context.extra_context = vec!["Shorten the last answer.".to_owned()];
    let (later, _) =
        conversation(&context, &[], &[], &[memory], &[], &[], &HashMap::new()).unwrap();

    let told = now.messages.len() - 2;
    assert_eq!(now.messages[..told], later.messages[..told]);
    assert!(matches!(now.messages[told], ChatMessage::Context(_)));
    assert_ne!(now.messages[told], later.messages[told]);
    // The user's words stay theirs alone: the checks on what they gave read
    // this message.
    assert_eq!(now.messages[told + 1..], [user("Quelle heure est-il ?")]);
    assert_eq!(later.messages[told + 1..], [user("Quelle heure est-il ?")]);
}
