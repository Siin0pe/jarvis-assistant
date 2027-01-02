//! The waiting tools close to the request are in it from the start
//! (ADR-0236): the model calls them without loading them first, the request
//! still fits the context, and a search that is not ready changes nothing.

use crate::support::fakes;

use std::sync::Arc;

use fakes::{
    FakeGate, FakeTools, agent, calls, context, returns, run, says, status, tool_names, turn,
};
use jarvis_core::RegisteredTool;
use jarvis_protocol::mock::MockTextEmbedder;
use jarvis_protocol::{PluginId, ToolSpec, TurnContext, TurnStatus, UserInput};
use serde_json::json;

/// `files.read`, then a connection of `rain` tools of about `words` words
/// each, and `linear_quiz`.
fn tools(rain: usize, words: usize) -> Arc<FakeTools> {
    let tools = FakeTools::new(&[("jarvis.files", "files.read", returns("le contenu"))]);
    let add = |name: String, description: String| {
        let tool = RegisteredTool {
            plugin_id: PluginId::new("mcp:linear"),
            spec: ToolSpec {
                name,
                description,
                input_schema: json!({ "type": "object" }),
            },
        };
        tools.tools.lock().push((tool, returns("fait")));
    };
    for n in 0..rain {
        add(
            format!("linear_rain_{n}"),
            format!("Tells the rain. {}", "Every drop. ".repeat(words / 2)),
        );
    }
    add(
        "linear_quiz".to_owned(),
        format!("Starts a quiz. {}", "Ten questions. ".repeat(words / 2)),
    );
    tools
}

fn knows_quiz() -> Arc<MockTextEmbedder> {
    Arc::new(MockTextEmbedder::new(&["rain", "quiz"]))
}

#[tokio::test]
async fn a_waiting_tool_close_to_the_request_is_called_at_once() {
    let tools = tools(100, 200);
    let model = fakes::model(vec![
        calls(&[("linear_quiz", "{}")]),
        says(&["C'est parti."]),
    ]);
    let gate = FakeGate::allowing();
    let engine = agent(&model, &tools, &gate).with_tool_search(knows_quiz());
    let events = run(&engine, context("lance un quiz", vec![])).await;

    assert_eq!(status(&events).0, TurnStatus::Done);
    assert_eq!(tools.called(), ["linear_quiz"]);
    let requests = model.requests();
    assert_eq!(requests.len(), 2, "no step to load it");
    let names = tool_names(&requests[0]);
    assert!(names.contains(&"linear_quiz"), "{names:?}");
    // What the search misses can still be loaded.
    assert!(names.contains(&"tools.load"), "{names:?}");
}

#[tokio::test]
async fn a_request_the_tools_at_hand_answer_changes_no_tool() {
    let gate = FakeGate::allowing();
    let mut asked = Vec::new();
    for knows in [&["contenu", "quiz"][..], &[][..]] {
        let tools = tools(100, 200);
        for name in ["files.read", "files.list"] {
            tools.tools.lock().push((
                RegisteredTool {
                    plugin_id: PluginId::new("jarvis.files"),
                    spec: ToolSpec {
                        name: format!("{name}_contenu"),
                        description: "Gives the contenu.".to_owned(),
                        input_schema: json!({ "type": "object" }),
                    },
                },
                returns("le contenu"),
            ));
        }
        let model = fakes::model(vec![says(&["Voilà."])]);
        let search = Arc::new(MockTextEmbedder::new(knows));
        let mut engine = agent(&model, &tools, &gate);
        if !knows.is_empty() {
            engine = engine.with_tool_search(search);
        }
        run(&engine, context("donne le contenu", vec![])).await;
        asked.push(format!("{:?}", tool_names(&model.requests()[0])));
    }
    assert_eq!(asked[0], asked[1]);
}

#[tokio::test]
async fn a_follow_up_finds_the_tool_of_the_request_before() {
    let before = turn(
        "t1",
        UserInput::Text {
            attachments: None,
            text: "lance un quiz".to_owned(),
        },
        "Fini.",
    );
    let tools = tools(100, 200);
    let model = fakes::model(vec![says(&["D'accord."])]);
    let gate = FakeGate::allowing();
    let engine = agent(&model, &tools, &gate).with_tool_search(knows_quiz());
    run(&engine, context("encore un", vec![before])).await;

    let requests = model.requests();
    let names = tool_names(&requests[0]);
    assert!(names.contains(&"linear_quiz"), "{names:?}");
}

#[tokio::test]
async fn only_what_fits_the_room_is_given() {
    // About 2,700 tokens each: one fits the room of 3,276, never two.
    let tools = tools(40, 1_400);
    let model = fakes::model(vec![says(&["Voilà."])]);
    let gate = FakeGate::allowing();
    let engine = agent(&model, &tools, &gate).with_tool_search(knows_quiz());
    run(&engine, context("lance un quiz", vec![])).await;

    let requests = model.requests();
    let given = tool_names(&requests[0])
        .into_iter()
        .filter(|name| name.starts_with("linear_"))
        .count();
    let most = 15_000 / 2_700;
    assert!((1..=most).contains(&given), "{given} tools given");
}

#[tokio::test]
async fn a_search_the_user_turned_off_gives_nothing_and_the_tools_still_load() {
    let tools = tools(100, 200);
    let model = fakes::model(vec![says(&["Voilà."])]);
    let gate = FakeGate::allowing();
    let engine = agent(&model, &tools, &gate).with_tool_search(knows_quiz());
    let off = TurnContext {
        tool_search: false,
        ..context("lance un quiz", vec![])
    };
    run(&engine, off).await;

    let requests = model.requests();
    let names = tool_names(&requests[0]);
    assert!(!names.contains(&"linear_quiz"), "{names:?}");
    assert!(names.contains(&"tools.load"), "{names:?}");
}

#[tokio::test]
async fn a_search_that_is_not_ready_leaves_the_request_as_it_was() {
    let gate = FakeGate::allowing();
    let without = fakes::model(vec![says(&["Voilà."])]);
    run(
        &agent(&without, &tools(100, 200), &gate),
        context("lance un quiz", vec![]),
    )
    .await;
    let silent = fakes::model(vec![says(&["Voilà."])]);
    let engine = agent(&silent, &tools(100, 200), &gate)
        .with_tool_search(Arc::new(MockTextEmbedder::silent()));
    run(&engine, context("lance un quiz", vec![])).await;

    assert_eq!(
        tool_names(&without.requests()[0]),
        tool_names(&silent.requests()[0])
    );
}
