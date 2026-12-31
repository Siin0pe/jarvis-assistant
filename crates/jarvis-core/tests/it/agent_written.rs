//! The answer a plugin wrote for the user, said in place of the model's
//! (ADR-0166).

use std::sync::Arc;

use jarvis_protocol::{ChatMessage, EngineEvent, FinishReason, Localized, RequestedToolCall};

use crate::support::fakes::{
    self, Answer, Behavior, FakeGate, FakeTools, agent, calls, context, returns, run, says,
};

const LIST: &str = "reminders.list";
const UPDATE: &str = "reminders.update";
const LISTED: &str = "le garage, aujourd'hui à 23:14.";
const MOVED: &str = "C'est noté : le garage, 11:00.";
const WRONG: &str = "Tu as un rappel demain à 23 h 14.";

fn writes(fr: &str) -> Behavior {
    Behavior::Writes(Localized::en_fr("In English", fr))
}

/// The reminders, and a plugin that writes nothing for the user.
fn plugins() -> Arc<FakeTools> {
    FakeTools::new(&[
        ("jarvis.reminders", LIST, writes(LISTED)),
        ("jarvis.reminders", UPDATE, writes(MOVED)),
        ("jarvis.system", "system.calculate", returns("399.33")),
    ])
}

/// Every piece of text said, and what the model read at its last step.
async fn turn(answers: Vec<Answer>, tools: &Arc<FakeTools>) -> (Vec<String>, Vec<ChatMessage>) {
    let model = fakes::model(answers);
    let gate = Arc::new(FakeGate {
        reads: vec![LIST.to_owned()],
        ..FakeGate::default()
    });
    let events = run(
        &agent(&model, tools, &gate),
        context("Mes rappels ?", vec![]),
    )
    .await;
    let said = events.iter().filter_map(|event| match event {
        EngineEvent::TextDelta(text) => Some(text.clone()),
        _ => None,
    });
    let last = model.requests().pop().map(|sent| sent.messages);
    (said.collect(), last.unwrap_or_default())
}

async fn heard(answers: Vec<Answer>) -> String {
    turn(answers, &plugins()).await.0.concat()
}

#[tokio::test]
async fn the_plugins_words_replace_the_models_which_goes_on_from_them() {
    let answers = vec![calls(&[(LIST, "{}")]), says(&[WRONG]), says(&[])];
    let (said, last) = turn(answers, &plugins()).await;
    assert_eq!(said.concat(), LISTED);
    let ChatMessage::Assistant { text, .. } = last.last().expect("a message") else {
        panic!("the model goes on from its own message: {last:?}");
    };
    assert_eq!(text, LISTED);
}

#[tokio::test]
async fn what_else_was_asked_is_added_on_its_own_line() {
    let answers = vec![
        calls(&[(LIST, "{}")]),
        says(&[WRONG, " Et une blague."]),
        says(&["\n\n", "Toc toc."]),
    ];
    assert_eq!(heard(answers).await, format!("{LISTED}\nToc toc."));
}

#[tokio::test]
async fn a_question_is_still_asked_when_nothing_is_added() {
    let asks = says(&[WRONG, " Lequel veux-tu annuler ?"]);
    let answers = vec![calls(&[(LIST, "{}")]), asks, says(&[])];
    let said = heard(answers).await;
    assert_eq!(said, format!("{LISTED}\nLequel veux-tu annuler ?"));
}

#[tokio::test]
async fn a_list_the_model_tells_is_said_from_its_second_line() {
    let answers = vec![
        calls(&[(LIST, "{}")]),
        says(&["Voici :\n- le garage", " demain", " à 23 h."]),
        says(&[]),
    ];
    assert_eq!(turn(answers, &plugins()).await.0, [LISTED]);
}

#[tokio::test]
async fn a_list_read_to_act_gives_way_to_the_change() {
    let tools = plugins();
    let answers = vec![
        calls(&[(LIST, "{}")]),
        calls(&[(UPDATE, "{}")]),
        says(&["C'est décalé à demain."]),
        says(&[]),
    ];
    let (said, _) = turn(answers, &tools).await;
    assert_eq!(tools.called(), [LIST, UPDATE]);
    assert_eq!(said.concat(), MOVED);
}

#[tokio::test]
async fn what_the_model_writes_before_a_call_is_said() {
    let writes_then_updates = {
        let mut events = fakes::text(&["Je décale."]);
        events.push(fakes::finished(
            FinishReason::ToolCalls,
            vec![RequestedToolCall {
                id: "m0".to_owned(),
                name: UPDATE.to_owned(),
                arguments: "{}".to_owned(),
            }],
        ));
        Answer::Events(events)
    };
    let answers = vec![
        calls(&[(LIST, "{}")]),
        writes_then_updates,
        says(&["C'est décalé à demain."]),
        says(&[]),
    ];
    let (said, _) = turn(answers, &plugins()).await;
    assert_eq!(said, ["Je décale.", MOVED]);
}

#[tokio::test]
async fn words_heard_before_a_silent_call_end_their_line() {
    let lists_then_calls = {
        let mut events = fakes::text(&["Voici :\n- le garage"]);
        events.push(fakes::finished(
            FinishReason::ToolCalls,
            vec![RequestedToolCall {
                id: "m0".to_owned(),
                name: UPDATE.to_owned(),
                arguments: "{".to_owned(),
            }],
        ));
        Answer::Events(events)
    };
    let answers = vec![
        calls(&[(LIST, "{}")]),
        lists_then_calls,
        says(&["C'est fait."]),
    ];
    assert_eq!(heard(answers).await, format!("{LISTED}\nC'est fait."));
}

#[tokio::test]
async fn two_changes_and_another_plugin_keep_every_exact_word() {
    let answers = vec![
        calls(&[(UPDATE, "{}")]),
        calls(&[(UPDATE, "{}"), ("system.calculate", "{}")]),
        says(&["Tout est fait, et cela fait 399,33."]),
        says(&["Cela fait 399,33."]),
    ];
    let said = heard(answers).await;
    assert_eq!(said, format!("{MOVED}\n{MOVED}\nCela fait 399,33."));
}

#[tokio::test]
async fn a_tool_called_after_the_words_does_not_say_them_again() {
    let answers = vec![
        calls(&[(LIST, "{}")]),
        says(&[WRONG]),
        calls(&[("system.calculate", "{}")]),
        says(&["Cela fait 399,33."]),
    ];
    let said = heard(answers).await;
    assert_eq!(said.matches(LISTED).count(), 1, "{said}");
    assert!(said.ends_with("Cela fait 399,33."), "{said}");
}

#[tokio::test]
async fn a_connected_server_never_speaks_for_jarvis() {
    let tools = FakeTools::new(&[("mcp:agenda", LIST, writes(LISTED))]);
    let answers = vec![calls(&[(LIST, "{}")]), says(&["Rien de prévu."])];
    assert_eq!(turn(answers, &tools).await.0.concat(), "Rien de prévu.");
}
