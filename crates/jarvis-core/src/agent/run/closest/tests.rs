use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use async_trait::async_trait;
use jarvis_protocol::mock::MockTextEmbedder;
use jarvis_protocol::{Embedding, TextEmbedder, ToolSpec};
use serde_json::json;

use super::{BATCH, CLOSEST, ClosestTools, LIMIT, LONGEST, excerpt, in_turns, tool_text};

fn tool(name: &str, description: &str) -> ToolSpec {
    ToolSpec {
        name: name.to_owned(),
        description: description.to_owned(),
        input_schema: json!({ "type": "object" }),
    }
}

/// Twenty tools about rain, then one about a quiz and one about a mail.
fn tools() -> Vec<ToolSpec> {
    let mut tools: Vec<ToolSpec> = (0..20)
        .map(|n| tool(&format!("sky.rain_{n}"), "Tells the rain."))
        .collect();
    tools.push(tool("study.quiz", "Starts a quiz. Ten questions."));
    tools.push(tool("google.send", "Sends a mail."));
    tools
}

#[tokio::test]
async fn the_closest_tools_come_first_and_their_number_is_bounded() {
    let tools = tools();
    let search = ClosestTools::new(Arc::new(MockTextEmbedder::new(&["rain", "quiz", "mail"])));
    let found = search
        .of(&tools.iter().collect::<Vec<_>>(), "a quiz", None)
        .await;
    assert_eq!(found.first(), Some(&"study.quiz"));
    assert_eq!(found.len(), CLOSEST);
}

#[tokio::test]
async fn a_follow_up_and_a_change_of_subject_both_find_their_tool() {
    let tools = tools();
    let tools: Vec<&ToolSpec> = tools.iter().collect();
    let search = ClosestTools::new(Arc::new(MockTextEmbedder::new(&["rain", "quiz", "mail"])));
    // Nothing in the request names its subject: the one before does.
    let found = search.of(&tools, "another one", Some("a quiz")).await;
    assert!(found[..2].contains(&"study.quiz"), "{found:?}");
    // The subject changed: the request alone stays first.
    let found = search.of(&tools, "a mail", Some("a quiz")).await;
    assert_eq!(found.first(), Some(&"google.send"));
}

#[tokio::test]
async fn an_embedder_that_is_not_ready_finds_nothing() {
    let tools = tools();
    let search = ClosestTools::new(Arc::new(MockTextEmbedder::silent()));
    let found = search
        .of(&tools.iter().collect::<Vec<_>>(), "a quiz", None)
        .await;
    assert!(found.is_empty(), "{found:?}");
}

#[tokio::test]
async fn a_tool_is_read_once_and_forgotten_once_gone() {
    let tools = tools();
    let all: Vec<&ToolSpec> = tools.iter().collect();
    let embedder = Arc::new(MockTextEmbedder::new(&["rain", "quiz", "mail"]));
    let search = ClosestTools::new(Arc::clone(&embedder) as _);
    search.of(&all, "first", None).await;
    search.of(&all, "second", None).await;
    assert_eq!(embedder.asked().len(), all.len() + 2);
    // The same tools, whatever their order.
    let reversed: Vec<&ToolSpec> = all.iter().rev().copied().collect();
    search.of(&reversed, "again", None).await;
    assert_eq!(embedder.asked().len(), all.len() + 3);
    search.of(&all[..1], "third", None).await;
    assert_eq!(search.known.lock().len(), 1);
}

/// Reads four batches, then takes longer than the turn waits, once.
#[derive(Default)]
struct Slow {
    inner: MockTextEmbedder,
    calls: AtomicUsize,
}

#[async_trait]
impl TextEmbedder for Slow {
    async fn embed(&self, texts: &[String]) -> Option<Vec<Embedding>> {
        if self.calls.fetch_add(1, Ordering::Relaxed) == 4 {
            tokio::time::sleep(2 * LIMIT).await;
        }
        self.inner.embed(texts).await
    }
}

#[tokio::test(start_paused = true)]
async fn a_search_cut_by_the_limit_goes_on_at_the_next_request() {
    let tools: Vec<ToolSpec> = (0..6 * BATCH)
        .map(|n| tool(&format!("tool_{n}"), "Does it."))
        .collect();
    let all: Vec<&ToolSpec> = tools.iter().collect();
    let slow = Arc::new(Slow::default());
    let search = ClosestTools::new(Arc::clone(&slow) as _);
    assert_eq!(search.of(&all, "first", None).await, Vec::<&str>::new());
    assert_eq!(search.known.lock().len(), 4 * BATCH);
    assert_eq!(search.of(&all, "second", None).await.len(), CLOSEST);
    // No tool was read twice.
    assert_eq!(slow.inner.asked().len(), all.len() + 1);
}

#[test]
fn a_tool_is_read_by_its_name_and_its_first_sentence() {
    assert_eq!(
        tool_text(&tool("study.quiz_start", " Starts a quiz. Ten questions. ")),
        "study quiz start. Starts a quiz"
    );
}

#[test]
fn a_long_request_keeps_its_start_and_its_end() {
    let text = format!("début{}fin", "é".repeat(2 * LONGEST));
    let kept = excerpt(&text, LONGEST);
    assert_eq!(kept.chars().count(), LONGEST);
    assert!(kept.starts_with("début") && kept.ends_with("fin"));
    assert_eq!(excerpt("court", LONGEST), "court");
}

#[test]
fn rankings_take_turns_and_name_each_place_once() {
    assert_eq!(in_turns(&[vec![2, 0, 1], vec![1, 2, 0]]), [2, 1, 0]);
    assert_eq!(in_turns(&[vec![1, 0]]), [1, 0]);
    assert_eq!(in_turns(&[]), Vec::<usize>::new());
}
