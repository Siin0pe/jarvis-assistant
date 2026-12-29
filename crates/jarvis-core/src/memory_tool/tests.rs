use std::sync::atomic::{AtomicUsize, Ordering};

use async_trait::async_trait;
use jarvis_protocol::{Lang, MEMORY_ITEM_MAX_BYTES, PluginId, ToolCallId};

use super::{
    Arc, CORE_PLUGIN, MEMORY_REMEMBER, MemoryControl, MemoryLink, PREFERENCE_MAX_CHARS, Remembered,
    TASK_MAX_CHARS, ToolCall, Value, check, is_procedure, is_remember, json, receipt, remembered,
    run, spec,
};

fn call(arguments: Value) -> ToolCall {
    ToolCall {
        id: ToolCallId::new("t1.1"),
        plugin_id: PluginId::new(CORE_PLUGIN),
        tool: MEMORY_REMEMBER.to_owned(),
        arguments,
        decision: None,
        summary: None,
        label: None,
    }
}

#[test]
fn reads_one_bounded_preference_or_procedure_and_nothing_else() {
    assert_eq!(
        remembered(&json!({ "text": "  je   préfère les réponses courtes " })),
        Ok(Remembered::Preference(
            "je préfère les réponses courtes".to_owned()
        ))
    );
    assert_eq!(
        remembered(&json!({
            "task": "  fiche   de révision ",
            "text": "  fais un plan   puis des exemples ",
        })),
        Ok(Remembered::Procedure {
            task: "fiche de révision".to_owned(),
            steps: "fais un plan puis des exemples".to_owned(),
        })
    );
    // A preference or procedure as long as allowed is kept, spaces collapsed.
    let longest = "a".repeat(PREFERENCE_MAX_CHARS);
    assert_eq!(
        remembered(&json!({ "text": longest })),
        Ok(Remembered::Preference("a".repeat(PREFERENCE_MAX_CHARS)))
    );
    let longest_task = "t".repeat(TASK_MAX_CHARS);
    assert_eq!(
        remembered(&json!({ "task": longest_task, "text": "etape 1" })),
        Ok(Remembered::Procedure {
            task: "t".repeat(TASK_MAX_CHARS),
            steps: "etape 1".to_owned(),
        })
    );

    for arguments in [
        json!({}),
        json!({ "text": 3 }),
        json!({ "text": "x", "kind": "preference" }),
        json!({ "text": "   " }),
        json!({ "text": "a".repeat(PREFERENCE_MAX_CHARS + 1) }),
        json!({ "task": "   ", "text": "un plan" }),
        json!({ "task": "?!?", "text": "un plan" }),
        json!({ "task": "t".repeat(TASK_MAX_CHARS + 1), "text": "un plan" }),
        json!({ "task": "fiche", "text": "   " }),
        json!({ "task": "fiche", "text": "a".repeat(PREFERENCE_MAX_CHARS + 1) }),
    ] {
        assert!(remembered(&arguments).is_err(), "{arguments}");
    }
}

#[test]
fn a_preference_or_procedure_beyond_the_item_bytes_is_refused() {
    // 300 characters fit their bytes; a four-byte character does not.
    let emoji = "😀".repeat(MEMORY_ITEM_MAX_BYTES / 4 + 1);
    assert!(emoji.chars().count() <= PREFERENCE_MAX_CHARS);
    let reason = remembered(&json!({ "text": emoji })).unwrap_err();
    assert!(reason.contains("bytes of UTF-8"), "{reason}");
    let proc_reason = remembered(&json!({ "task": "fiche", "text": emoji })).unwrap_err();
    assert!(proc_reason.contains("bytes of UTF-8"), "{proc_reason}");
}

#[test]
fn the_longest_text_is_refused_in_a_readable_way() {
    let reason = remembered(&json!({ "text": "a".repeat(PREFERENCE_MAX_CHARS + 1) })).unwrap_err();
    assert!(
        reason.starts_with("memory.remember takes at most 300 characters;"),
        "{reason}"
    );
    let task_reason =
        remembered(&json!({ "task": "t".repeat(TASK_MAX_CHARS + 1), "text": "x" })).unwrap_err();
    assert!(
        task_reason.starts_with("memory.remember task takes at most 80 characters;"),
        "{task_reason}"
    );
}

#[test]
fn only_the_cores_tool_is_the_memorys_and_non_null_task_marks_a_procedure() {
    assert!(is_remember(&call(json!({ "text": "a" }))));
    assert!(!is_procedure(&call(json!({ "text": "a" }))));
    assert!(!is_procedure(&call(json!({ "text": "a", "task": null }))));
    assert!(is_procedure(&call(json!({ "text": "a", "task": "fiche" }))));
    // Fails closed on a malformed non-null task.
    assert!(is_procedure(&call(json!({ "text": "a", "task": 42 }))));
    let mut other = call(json!({ "text": "a", "task": "fiche" }));
    other.plugin_id = PluginId::new("jarvis.files");
    assert!(!is_remember(&other));
    assert!(!is_procedure(&other));
    assert_eq!(check(&other), Ok(()), "another plugin's call is not ours");
}

#[test]
fn the_spec_asks_for_required_text_and_optional_task() {
    let spec = spec();
    assert_eq!(spec.name, MEMORY_REMEMBER);
    assert_eq!(spec.input_schema["required"], json!(["text"]));
    assert!(spec.input_schema["properties"]["task"].is_object());
    assert_eq!(spec.input_schema["additionalProperties"], false);
    assert!(spec.description.contains("preference"), "{spec:?}");
    assert!(spec.description.contains("procedure"), "{spec:?}");
}

#[test]
fn a_procedure_words_its_own_receipt_while_a_preference_uses_its_template() {
    let proc_call = call(json!({ "task": "fiche de révision", "text": "un plan" }));
    assert_eq!(
        receipt(&proc_call, true, Lang::Fr).as_deref(),
        Some("Procédure retenue pour « fiche de révision »")
    );
    assert_eq!(
        receipt(&proc_call, false, Lang::Fr).as_deref(),
        Some("Retenir la procédure pour « fiche de révision »")
    );
    assert_eq!(
        receipt(&proc_call, true, Lang::En).as_deref(),
        Some("Procedure remembered for “fiche de révision”")
    );
    let pref_call = call(json!({ "text": "sois bref" }));
    assert_eq!(receipt(&pref_call, true, Lang::Fr), None);
}

#[derive(Default)]
struct FakeControl {
    remembers: AtomicUsize,
}

#[async_trait]
impl MemoryControl for FakeControl {
    async fn remember(self: Arc<Self>, item: Remembered) -> Result<String, String> {
        self.remembers.fetch_add(1, Ordering::SeqCst);
        match item {
            Remembered::Preference(text) => Ok(format!("kept {text}")),
            Remembered::Procedure { task, steps } => Ok(format!("kept {task}: {steps}")),
        }
    }
}

fn bound() -> (MemoryLink, Arc<FakeControl>) {
    let link = MemoryLink::default();
    let control = Arc::new(FakeControl::default());
    let as_dyn: Arc<dyn MemoryControl> = control.clone();
    link.bind(Arc::downgrade(&as_dyn));
    (link, control)
}

#[tokio::test]
async fn run_reaches_the_answerer_with_the_read_preference_or_procedure() {
    let (link, control) = bound();
    assert_eq!(
        run(&link, &call(json!({ "text": "  appelle-moi Alex " }))).await,
        Ok("kept appelle-moi Alex".to_owned())
    );
    assert_eq!(
        run(
            &link,
            &call(json!({ "task": "  fiche ", "text": "  un   plan " }))
        )
        .await,
        Ok("kept fiche: un plan".to_owned())
    );
    assert_eq!(control.remembers.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn run_refuses_an_unreadable_text_before_reaching_the_answerer() {
    let (link, control) = bound();
    let err = run(
        &link,
        &call(json!({ "text": "a".repeat(PREFERENCE_MAX_CHARS + 1) })),
    )
    .await
    .unwrap_err();
    assert!(err.contains("at most 300 characters"), "{err}");
    assert_eq!(control.remembers.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn run_refuses_when_nothing_answers_the_memory() {
    let link = MemoryLink::default();
    assert_eq!(
        run(&link, &call(json!({ "text": "sois bref" }))).await,
        Err("the memory cannot be reached".to_owned())
    );
}

#[tokio::test]
async fn a_link_binds_once() {
    let link = MemoryLink::default();
    assert!(!link.is_bound());
    let first = Arc::new(FakeControl::default());
    let second = Arc::new(FakeControl::default());
    let first_dyn: Arc<dyn MemoryControl> = first.clone();
    link.bind(Arc::downgrade(&first_dyn));
    let second_dyn: Arc<dyn MemoryControl> = second.clone();
    link.bind(Arc::downgrade(&second_dyn));
    assert!(link.is_bound());
    run(&link, &call(json!({ "text": "sois bref" })))
        .await
        .unwrap();
    assert_eq!(first.remembers.load(Ordering::SeqCst), 1);
    assert_eq!(second.remembers.load(Ordering::SeqCst), 0);
}

#[test]
fn a_procedures_task_and_steps_share_the_bytes_of_one_item() {
    let task = "é".repeat(TASK_MAX_CHARS);
    let room = MEMORY_ITEM_MAX_BYTES - task.len();
    let fits = json!({ "task": task.as_str(), "text": "a".repeat(room) });
    assert!(remembered(&fits).is_ok());
    let past = json!({ "task": task.as_str(), "text": "a".repeat(room + 1) });
    assert!(remembered(&past).unwrap_err().contains("together"));
}
