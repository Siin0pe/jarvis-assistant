//! The long-term memory (EF-29): nothing kept at a conversation's close, the
//! newest preferences and procedures recalled in the next turn's prompt, the
//! switch of the settings, and `memory.list`, `memory.update`,
//! `memory.forget`, `memory.clear`.

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]

use crate::support::fakes;
use crate::support::orchestrator as support;
use crate::support::sessions;

use fakes::{FakeTools, says, told};
use jarvis_protocol::{
    Command, CommandError, CommandOutcome, CoreSettings, Lang, MemoryId, MemoryItem, MemoryKind,
    MemoryStore, PageSize,
};
use sessions::{handle, turn};
use support::{Setup, setup};

fn item(id: &str, content: &str, at: u64) -> MemoryItem {
    MemoryItem {
        id: MemoryId::new(id),
        kind: MemoryKind::Request,
        content: content.into(),
        task: None,
        source_session: None,
        created_at_ms: jarvis_protocol::Timestamp::new(at),
    }
}

/// What the model's last request was told beside its words.
fn last_told(s: &Setup) -> String {
    told(s.model.requests().last().unwrap())
}

async fn set_memory(s: &Setup, memory: bool) {
    let CommandOutcome::Settings { settings } = handle(&s.orchestrator, Command::SettingsGet).await
    else {
        panic!("no settings");
    };
    let outcome = handle(
        &s.orchestrator,
        Command::SettingsUpdate {
            settings: Box::new(CoreSettings { memory, ..settings }),
        },
    )
    .await;
    assert_eq!(outcome, CommandOutcome::Accepted);
}

#[tokio::test]
async fn a_closed_conversation_adds_nothing_to_the_memory_and_keeps_what_it_held() {
    let mut s = setup(
        vec![says(&["Voilà."]), says(&["Voilà."])],
        FakeTools::new(&[]),
        false,
    );
    // A past request kept by an earlier version stays as it is.
    let old = item("m1", "mets du jazz", 1);
    s.memory.remember(std::slice::from_ref(&old)).unwrap();
    turn(&mut s, "J'ai rendez-vous chez le dentiste").await;
    let session = s.orchestrator.session_id().unwrap();
    handle(&s.orchestrator, Command::ListenStop).await;

    assert_eq!(
        handle(
            &s.orchestrator,
            Command::HistoryResume {
                session_id: session.clone()
            }
        )
        .await,
        CommandOutcome::Accepted
    );
    turn(&mut s, "Quelle heure est-il ?").await;
    handle(&s.orchestrator, Command::ListenStop).await;
    s.sessions.flush().await;

    assert!(s.history.session(&session).is_some());
    let CommandOutcome::Memory { items, total, .. } = handle(
        &s.orchestrator,
        Command::MemoryList {
            after: None,
            limit: PageSize::MAX,
        },
    )
    .await
    else {
        panic!("no page");
    };
    assert_eq!((items, total), (vec![old], 1));
}

#[tokio::test]
async fn the_next_turn_reads_the_newest_preferences_and_procedures_without_requests() {
    let mut s = setup(vec![says(&["C'est parti."])], FakeTools::new(&[]), false);
    s.memory
        .remember(&[
            MemoryItem {
                kind: MemoryKind::Preference,
                ..item("m1", "sois bref", 1)
            },
            MemoryItem {
                kind: MemoryKind::Procedure,
                task: Some("fiche de révision".into()),
                ..item("p1", "fais un plan", 2)
            },
            item("m2", "mets du jazz dans le salon", 3),
        ])
        .unwrap();

    turn(&mut s, "Remets le jazz").await;

    assert_eq!(s.memory.recalls(), 1);
    let prompt = last_told(&s);
    assert!(
        prompt.contains("\n- fiche de révision: fais un plan"),
        "{prompt}"
    );
    assert!(prompt.contains("\n- sois bref]"), "{prompt}");
    assert!(!prompt.contains("mets du jazz dans le salon"), "{prompt}");
}

#[tokio::test]
async fn a_memory_that_cannot_be_read_does_not_stop_the_turn() {
    let mut s = setup(vec![says(&["C'est parti."])], FakeTools::new(&[]), false);
    s.memory.fail(true);
    turn(&mut s, "Mets du jazz").await;
    assert_eq!(s.model.requests().len(), 1);
    assert!(!last_told(&s).contains("earlier conversations"));
}

#[tokio::test]
async fn switched_off_the_memory_keeps_and_recalls_nothing() {
    let mut s = setup(vec![says(&["Voilà."])], FakeTools::new(&[]), false);
    let preference = MemoryItem {
        kind: MemoryKind::Preference,
        ..item("m1", "mets du jazz", 1)
    };
    s.memory
        .remember(std::slice::from_ref(&preference))
        .unwrap();
    set_memory(&s, false).await;

    turn(&mut s, "Remets le jazz").await;
    assert_eq!(s.memory.recalls(), 0);
    assert!(!last_told(&s).contains("mets du jazz"));
    handle(&s.orchestrator, Command::ListenStop).await;
    assert_eq!(s.memory.items(), [preference]);
}

#[tokio::test]
async fn memory_commands_list_by_page_forget_and_clear() {
    let s = setup(Vec::new(), FakeTools::new(&[]), false);
    s.memory
        .remember(&[
            item("a", "un", 1),
            item("b", "deux", 2),
            item("c", "trois", 3),
        ])
        .unwrap();

    let CommandOutcome::Memory { items, total, next } = handle(
        &s.orchestrator,
        Command::MemoryList {
            after: None,
            limit: PageSize::new(2).unwrap(),
        },
    )
    .await
    else {
        panic!("no page");
    };
    assert_eq!(items, [item("c", "trois", 3), item("b", "deux", 2)]);
    assert_eq!(total, 3);
    let CommandOutcome::Memory { items, next, .. } = handle(
        &s.orchestrator,
        Command::MemoryList {
            after: next,
            limit: PageSize::new(2).unwrap(),
        },
    )
    .await
    else {
        panic!("no second page");
    };
    assert_eq!((items, next), (vec![item("a", "un", 1)], None));

    let forget = |id: &str| Command::MemoryForget {
        id: MemoryId::new(id),
    };
    assert_eq!(
        handle(&s.orchestrator, forget("b")).await,
        CommandOutcome::Accepted
    );
    assert_eq!(
        handle(&s.orchestrator, forget("b")).await,
        CommandOutcome::Rejected {
            error: CommandError::UnknownMemoryItem {
                id: MemoryId::new("b")
            }
        }
    );
    assert_eq!(s.memory.items().len(), 2);
    assert_eq!(
        handle(&s.orchestrator, Command::MemoryClear).await,
        CommandOutcome::Accepted
    );
    assert_eq!(s.memory.items(), []);
}

#[tokio::test]
async fn a_memory_that_fails_is_refused_without_its_reason() {
    let s = setup(Vec::new(), FakeTools::new(&[]), false);
    s.memory.fail(true);
    let refused = CommandOutcome::Rejected {
        error: CommandError::MemoryUnavailable,
    };
    for command in [
        Command::MemoryList {
            after: None,
            limit: PageSize::MAX,
        },
        Command::MemoryUpdate {
            id: MemoryId::new("m1"),
            content: "mets du rock".into(),
        },
        Command::MemoryForget {
            id: MemoryId::new("m1"),
        },
        Command::MemoryClear,
    ] {
        assert_eq!(handle(&s.orchestrator, command).await, refused);
    }
}

fn correct(id: &str, content: impl Into<String>) -> Command {
    Command::MemoryUpdate {
        id: MemoryId::new(id),
        content: content.into(),
    }
}

fn contents(s: &Setup) -> Vec<String> {
    let items = s.memory.items();
    items.into_iter().map(|item| item.content).collect()
}

#[tokio::test]
async fn a_corrected_memory_replaces_the_old_text_from_the_next_request() {
    let mut s = setup(vec![says(&["Voilà."])], FakeTools::new(&[]), false);
    let preference = MemoryItem {
        kind: MemoryKind::Preference,
        ..item("m1", "mets du jazz", 1)
    };
    s.memory
        .remember(std::slice::from_ref(&preference))
        .unwrap();

    assert_eq!(
        handle(&s.orchestrator, correct("m1", "  écoute   Bach ")).await,
        CommandOutcome::Accepted
    );

    assert_eq!(
        s.memory.items(),
        [MemoryItem {
            kind: MemoryKind::Preference,
            ..item("m1", "écoute Bach", 1)
        }]
    );
    turn(&mut s, "Jazz ?").await;
    let prompt = last_told(&s);
    assert!(prompt.contains("\n- écoute Bach]"), "{prompt}");
    assert!(!prompt.contains("mets du jazz"), "{prompt}");
}

#[tokio::test]
async fn a_refused_correction_is_said_in_the_language_of_the_settings() {
    let s = setup(Vec::new(), FakeTools::new(&[]), false);
    s.memory.remember(&[item("m1", "mets du jazz", 1)]).unwrap();
    let CommandOutcome::Settings { settings } = handle(&s.orchestrator, Command::SettingsGet).await
    else {
        panic!("no settings");
    };
    let english = CoreSettings {
        language: Lang::En,
        ..settings
    };
    let update = Command::SettingsUpdate {
        settings: Box::new(english),
    };
    assert_eq!(
        handle(&s.orchestrator, update).await,
        CommandOutcome::Accepted
    );

    assert_eq!(
        handle(&s.orchestrator, correct("m1", "   ")).await,
        CommandOutcome::Rejected {
            error: CommandError::InvalidArgument {
                reason: "Write the text of the memory.".into()
            }
        }
    );
}

#[tokio::test]
async fn a_correction_takes_the_limits_of_a_new_memory_of_its_kind() {
    let s = setup(Vec::new(), FakeTools::new(&[]), false);
    let preference = MemoryItem {
        kind: MemoryKind::Preference,
        ..item("p", "sois bref", 2)
    };
    let procedure = MemoryItem {
        kind: MemoryKind::Procedure,
        task: Some("fiche".into()),
        ..item("proc", "un plan puis des exemples", 3)
    };
    let kept = [item("m1", "mets du jazz", 1), preference, procedure];
    s.memory.remember(&kept).unwrap();

    for (id, text) in [
        ("m1", "   ".to_owned()),
        ("m1", "é".repeat(201)),
        ("p", "a".repeat(301)),
        ("proc", "a".repeat(301)),
    ] {
        let outcome = handle(&s.orchestrator, correct(id, text)).await;
        assert!(
            matches!(
                outcome,
                CommandOutcome::Rejected {
                    error: CommandError::InvalidArgument { .. }
                }
            ),
            "{id}: {outcome:?}"
        );
    }
    assert_eq!(
        handle(&s.orchestrator, correct("p", "mets du jazz")).await,
        CommandOutcome::Rejected {
            error: CommandError::MemoryItemExists
        }
    );
    assert_eq!(
        handle(&s.orchestrator, correct("gone", "a")).await,
        CommandOutcome::Rejected {
            error: CommandError::UnknownMemoryItem {
                id: MemoryId::new("gone")
            }
        }
    );
    assert_eq!(s.memory.items(), kept);
    // A request is not held to a preference's characters.
    assert_eq!(
        handle(&s.orchestrator, correct("m1", "a".repeat(400))).await,
        CommandOutcome::Accepted
    );
}
