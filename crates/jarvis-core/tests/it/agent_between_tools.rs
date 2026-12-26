//! What a turn that chains tools says (ADR-0118): no pre-tool claim before
//! the first call, nothing between two tools, then the answer.

use crate::support::fakes;

use std::sync::Arc;

use fakes::{Answer, Behavior, FakeGate, FakeTools, agent, context, returns, run, says, status};
use jarvis_protocol::{
    ChatMessage, EngineEvent, FinishReason, RequestedToolCall, Thinking, TurnStatus,
};

/// A gate that allows every call, `tool` giving figures that change.
fn live_gate(tool: &str) -> Arc<FakeGate> {
    Arc::new(FakeGate {
        live: vec![tool.to_owned()],
        ..FakeGate::default()
    })
}

/// The model writes `text`, then asks for one call of `tool`.
fn writes_then_calls(text: &[&str], tool: &str) -> Answer {
    let mut events = fakes::text(text);
    events.push(fakes::finished(
        FinishReason::ToolCalls,
        vec![RequestedToolCall {
            id: "m0".to_owned(),
            name: tool.to_owned(),
            arguments: "{}".to_owned(),
        }],
    ));
    Answer::Events(events)
}

/// The turn's events, text joined between the steps: `text:…`, `use`,
/// `result`, `done`.
fn story(events: &[EngineEvent]) -> Vec<String> {
    let mut story: Vec<String> = Vec::new();
    for event in events {
        match event {
            EngineEvent::TextDelta(text) => match story.last_mut() {
                Some(last) if last.starts_with("text:") => last.push_str(text),
                _ => story.push(format!("text:{text}")),
            },
            EngineEvent::ToolUse(_) => story.push("use".to_owned()),
            EngineEvent::ToolResult { .. } => story.push("result".to_owned()),
            EngineEvent::Done { .. } => story.push("done".to_owned()),
            _ => {}
        }
    }
    story
}

#[tokio::test]
async fn a_turn_of_three_tools_says_only_the_answer() {
    let model = fakes::model(vec![
        writes_then_calls(&["Je cherche", " sur le web."], "web.search"),
        writes_then_calls(&["Rien de clair, ", "je regarde la page."], "web.fetch"),
        writes_then_calls(&["Je vérifie une autre source."], "web.fetch"),
        says(&["Le musée ouvre à 9 h.", " Il ferme à 18 h."]),
    ]);
    let tools = FakeTools::new(&[
        ("jarvis.web", "web.search", returns("résultats")),
        ("jarvis.web", "web.fetch", returns("page")),
    ]);
    let gate = FakeGate::allowing();
    let events = run(
        &agent(&model, &tools, &gate),
        context("à quelle heure ouvre le musée ?", vec![]),
    )
    .await;

    assert_eq!(
        story(&events),
        [
            "use",
            "result",
            "use",
            "result",
            "use",
            "result",
            "text:Le musée ouvre à 9 h. Il ferme à 18 h.",
            "done",
        ]
    );
    assert_eq!(status(&events).0, TurnStatus::Done);
    // The model reads back everything it wrote.
    let last = &model.requests()[3];
    let written: Vec<&str> = last
        .messages
        .iter()
        .filter_map(|message| match message {
            ChatMessage::Assistant { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        written,
        [
            "Je cherche sur le web.",
            "Rien de clair, je regarde la page.",
            "Je vérifie une autre source.",
        ]
    );
}

#[tokio::test]
async fn a_cut_step_after_a_tool_keeps_the_text_it_wrote() {
    let mut cut = fakes::text(&["La réponse est"]);
    cut.push(fakes::finished(
        FinishReason::Length,
        vec![RequestedToolCall {
            id: "m0".to_owned(),
            name: "web.search".to_owned(),
            arguments: "{}".to_owned(),
        }],
    ));
    let model = fakes::model(vec![
        writes_then_calls(&[], "web.search"),
        Answer::Events(cut),
    ]);
    let tools = FakeTools::new(&[("jarvis.web", "web.search", returns("résultats"))]);
    let events = run(
        &agent(&model, &tools, &FakeGate::allowing()),
        context("cherche", vec![]),
    )
    .await;

    let said: String = events
        .iter()
        .filter_map(|event| match event {
            EngineEvent::TextDelta(text) => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(said.starts_with("La réponse est\n"), "{said}");
    // Only the first step's call ran: the cut one did not.
    assert_eq!(tools.called(), ["web.search"]);
}

#[tokio::test]
async fn a_live_figure_written_before_its_call_is_dropped_everywhere() {
    let model = fakes::model(vec![
        writes_then_calls(&["Le bitcoin est à 101 950 dollars.", "\n"], "web.api"),
        says(&["Le bitcoin est à 47 558 dollars."]),
    ]);
    let tools = FakeTools::new(&[("jarvis.web", "web.api", returns("47558"))]);
    let gate = live_gate("web.api");
    let events = run(
        &agent(&model, &tools, &gate),
        context("le bitcoin est à combien ?", vec![]),
    )
    .await;

    assert_eq!(
        story(&events),
        [
            "use",
            "result",
            "text:Le bitcoin est à 47 558 dollars.",
            "done"
        ]
    );
    let read_back = format!("{:?}", model.requests()[1].messages);
    assert!(!read_back.contains("101 950"));
}

/// What the turn asking `request` says, and how each of its steps thought,
/// `live` being the tool that gives figures that change.
async fn asked(request: &str, live: &str, answers: Vec<Answer>) -> (Vec<String>, Vec<Thinking>) {
    let model = fakes::model(answers);
    let tools = FakeTools::new(&[("jarvis.web", "web.api", returns("7 °C"))]);
    let gate = live_gate(live);
    let events = run(&agent(&model, &tools, &gate), context(request, vec![])).await;
    let thinking = model.requests().iter().map(|r| r.thinking).collect();
    (story(&events), thinking)
}

const LIVE: &str = "quel temps fait-il à Lyon ?";

#[tokio::test]
async fn a_live_figure_is_thought_about_at_the_first_step_only() {
    let answers = || vec![writes_then_calls(&[], "web.api"), says(&["Il fait 7 °C."])];
    let short = Thinking::Budget(32);
    let (_, thinking) = asked(LIVE, "web.api", answers()).await;
    assert_eq!(thinking, [short, Thinking::Off]);
    for (request, live) in [
        ("qui a peint la Joconde ?", "web.api"),
        (LIVE, "other.tool"),
    ] {
        let (_, thinking) = asked(request, live, answers()).await;
        assert_eq!(thinking, [Thinking::Off, Thinking::Off], "{request} {live}");
    }
}

#[tokio::test]
async fn a_live_figure_from_memory_is_replaced_by_an_honest_notice() {
    let notice = "text:Je n'ai pas pu vérifier, alors je préfère ne pas te donner de chiffre.";
    for from_memory in ["Il fait 12 °C à Lyon.", "Je vais vérifier la météo."] {
        let (story, thinking) = asked(LIVE, "web.api", vec![says(&[from_memory])]).await;
        assert_eq!(story, [notice, "done"], "{from_memory}");
        assert_eq!(thinking.len(), 1);
    }
}

#[tokio::test]
async fn a_calculation_done_with_no_call_is_asked_again_once() {
    let request = "combien font 17 fois 23 ?";
    let short = Thinking::Budget(32);
    // Counted by the tool at the second try: the first figure is never said.
    let answers = vec![
        says(&["Ça fait 381."]),
        writes_then_calls(&["Ça fait 381."], "web.api"),
        says(&["Ça fait 391."]),
    ];
    let (story, thinking) = asked(request, "other.tool", answers).await;
    assert_eq!(story, ["use", "result", "text:Ça fait 391.", "done"]);
    assert_eq!(thinking, [Thinking::Off, short, Thinking::Off]);
    // Still no call: the second answer stands.
    let answers = vec![says(&["Ça fait 391."]), says(&["Ça fait 391."])];
    let (story, thinking) = asked(request, "other.tool", answers).await;
    assert_eq!(story, ["text:Ça fait 391.", "done"]);
    assert_eq!(thinking, [Thinking::Off, short]);
    // Called at once: nothing more to wait for.
    let answers = vec![writes_then_calls(&[], "web.api"), says(&["Ça fait 391."])];
    let (_, thinking) = asked(request, "other.tool", answers).await;
    assert_eq!(thinking, [Thinking::Off, Thinking::Off]);
}

#[tokio::test]
async fn a_refused_calculation_is_not_finished_in_the_head() {
    let model = fakes::model(vec![
        writes_then_calls(&[], "web.api"),
        says(&["Ça fait 25 h."]),
        writes_then_calls(&[], "web.api"),
        says(&["Ça fait 26 h 15."]),
    ]);
    let refused = Behavior::Fails("it reads in two ways".to_owned());
    let tools = FakeTools::new(&[("jarvis.web", "web.api", refused)]);
    let events = run(
        &agent(&model, &tools, &live_gate("other.tool")),
        context("3 nuits de 21h15 à 6h, ça fait combien d'heures ?", vec![]),
    )
    .await;
    // Asked again once: what follows stands, refused or not.
    assert_eq!(
        story(&events),
        [
            "use",
            "result",
            "use",
            "result",
            "text:Ça fait 26 h 15.",
            "done"
        ]
    );
    let thinking: Vec<Thinking> = model.requests().iter().map(|r| r.thinking).collect();
    let (off, short) = (Thinking::Off, Thinking::Budget(32));
    assert_eq!(thinking, [off, off, short, off]);
}

#[tokio::test]
async fn a_live_request_may_be_answered_by_a_question() {
    let (story, _) = asked(
        "quel temps fait-il ?",
        "web.api",
        vec![says(&["Dans quelle ville ?"])],
    )
    .await;
    assert_eq!(story, ["text:Dans quelle ville ?", "done"]);
}

#[tokio::test]
async fn a_narrated_step_and_a_disproved_refusal_are_said_only_when_the_tool_succeeded() {
    let refusal = "Je n'ai pas accès aux deux derniers emails… ";
    let given = "Voici tes deux derniers emails :\n1. Alex";
    let turn = async |behavior: Behavior| {
        let model = fakes::model(vec![
            writes_then_calls(&["Je charge les ", "outils nécessaires…"], "mail.read"),
            says(&[refusal, "Voici tes deux derniers ", "emails :\n", "1. Alex"]),
        ]);
        let tools = FakeTools::new(&[("jarvis.mail", "mail.read", behavior)]);
        let events = run(
            &agent(&model, &tools, &FakeGate::allowing()),
            context("Lis-moi mes deux derniers mails.", vec![]),
        )
        .await;
        story(&events)
    };

    assert_eq!(
        turn(returns("two mails")).await,
        ["use", "result", &format!("text:{given}"), "done"]
    );
    assert_eq!(
        turn(Behavior::Fails("no account".to_owned())).await,
        ["use", "result", &format!("text:{refusal}{given}"), "done"]
    );
}

#[tokio::test]
async fn a_refusal_stays_after_a_call_that_was_set_aside_or_malformed() {
    let said = "Je n'ai pas accès à tes mails. Voici tes mails :\n1. Alex";
    // Markup of the model's own in a text, then arguments that are not JSON.
    for arguments in [r#"{"query":"mails</think>"}"#, "{"] {
        let model = fakes::model(vec![
            fakes::calls(&[("mail.read", arguments)]),
            fakes::calls(&[("mail.read", "{}")]),
            says(&[said]),
        ]);
        let tools = FakeTools::new(&[("jarvis.mail", "mail.read", returns("one mail"))]);
        let events = run(
            &agent(&model, &tools, &FakeGate::allowing()),
            context("Lis-moi mes mails.", vec![]),
        )
        .await;

        assert_eq!(tools.called(), ["mail.read"], "{arguments}");
        let story = story(&events);
        assert!(story.contains(&format!("text:{said}")), "{story:?}");
    }
}
