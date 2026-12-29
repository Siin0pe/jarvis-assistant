//! An answer that says Jarvis changed something after tools that only read is
//! asked again, then denied: seen in the running app, « Je t'ai annulé le
//! rappel… » after `reminders.list` alone (JAR-502). So is one that ends on a
//! step it does not call, « Je vais essayer… » (JAR-527).

use crate::support::fakes;

use std::sync::Arc;

use fakes::{FakeGate, FakeTools, agent, calls, context, returns, run, says};
use jarvis_protocol::EngineEvent;

const CLAIM: &str = "Je t'ai annulé le rappel « Pain ». Il est supprimé.";

/// What the turn says for `script`, and how many times the model was asked.
async fn turn(script: Vec<fakes::Answer>) -> (String, usize) {
    let model = fakes::model(script);
    let tools = FakeTools::new(&[
        ("jarvis.reminders", "reminders.list", returns("- r1")),
        ("jarvis.reminders", "reminders.cancel", returns("cancelled")),
    ]);
    let gate = Arc::new(FakeGate {
        reads: vec!["reminders.list".to_owned()],
        ..FakeGate::default()
    });
    let events = run(
        &agent(&model, &tools, &gate),
        context("Annule tous mes rappels.", vec![]),
    )
    .await;
    let said = events
        .iter()
        .filter_map(|event| match event {
            EngineEvent::TextDelta(text) => Some(text.as_str()),
            _ => None,
        })
        .collect();
    (said, model.requests().len())
}

#[tokio::test]
async fn a_change_claimed_after_a_reading_is_asked_again_then_denied() {
    let (said, asked) = turn(vec![
        calls(&[("reminders.list", "{}")]),
        says(&[CLAIM]),
        says(&["C'est bien annulé."]),
    ])
    .await;
    assert_eq!(
        said,
        format!("{CLAIM}\nEn fait, rien n'a été fait pour l'instant.")
    );
    assert_eq!(asked, 3);
}

#[tokio::test]
async fn the_second_try_may_call_the_tool_it_forgot() {
    let (said, asked) = turn(vec![
        calls(&[("reminders.list", "{}")]),
        says(&[CLAIM]),
        calls(&[("reminders.cancel", r#"{"id":"r1"}"#)]),
        says(&["C'est annulé."]),
    ])
    .await;
    assert_eq!(said, format!("{CLAIM}\nC'est annulé."));
    assert_eq!(asked, 4);
}

#[tokio::test]
async fn a_change_a_tool_made_and_an_answer_about_what_was_read_stay() {
    let (said, asked) = turn(vec![
        calls(&[("reminders.list", "{}")]),
        calls(&[("reminders.cancel", r#"{"id":"r1"}"#)]),
        says(&[CLAIM]),
    ])
    .await;
    assert_eq!((said.as_str(), asked), (CLAIM, 3));

    let listed = "Tu as un rappel : « Pain ».";
    let (said, asked) = turn(vec![calls(&[("reminders.list", "{}")]), says(&[listed])]).await;
    assert_eq!((said.as_str(), asked), (listed, 2));
}

#[tokio::test]
async fn a_step_announced_after_a_reading_is_asked_again_and_called() {
    let announced = "Je vois le rappel. Je vais essayer de l'annuler.";
    let (said, asked) = turn(vec![
        calls(&[("reminders.list", "{}")]),
        says(&[announced]),
        calls(&[("reminders.cancel", r#"{"id":"r1"}"#)]),
        says(&["C'est annulé."]),
    ])
    .await;
    assert_eq!(said, format!("{announced}\nC'est annulé."));
    assert_eq!(asked, 4);

    let (said, asked) = turn(vec![
        calls(&[("reminders.list", "{}")]),
        says(&[announced]),
        says(&["Je vais l'annuler."]),
    ])
    .await;
    assert_eq!(
        said,
        format!("{announced}\nEn fait, rien n'a été fait pour l'instant.")
    );
    assert_eq!(asked, 3);
}

/// Said after a listing, with nothing cancelled nor created (JAR-635).
#[tokio::test]
async fn a_change_said_in_the_present_after_a_reading_is_asked_again() {
    for claim in [
        "Je vois que tu as un minuteur à 14h41. Je l'annule maintenant.",
        "Je vois que tu as un minuteur à 14h41. Je l'annule maintenant. Ensuite, je créerai un \
         nouveau minuteur de cinq minutes à partir de maintenant.",
    ] {
        let (said, asked) = turn(vec![
            calls(&[("reminders.list", "{}")]),
            says(&[claim]),
            calls(&[("reminders.cancel", r#"{"id":"r1"}"#)]),
            says(&["C'est annulé."]),
        ])
        .await;
        assert_eq!((said, asked), (format!("{claim}\nC'est annulé."), 4));
    }
}

/// The second try read, and still changed nothing.
#[tokio::test]
async fn a_change_claimed_after_the_second_trys_reading_is_denied() {
    let (said, asked) = turn(vec![
        says(&["Je l'annule."]),
        calls(&[("reminders.list", "{}")]),
        says(&[CLAIM]),
    ])
    .await;
    assert_eq!(
        said,
        format!("{CLAIM}\nEn fait, rien n'a été fait pour l'instant.")
    );
    assert_eq!(asked, 3);
}

/// It was heard, and the second try only read.
#[tokio::test]
async fn a_claim_already_said_is_denied_when_its_second_try_only_reads() {
    let question = "Tu as un rappel : « Pain ». C'est lui ?";
    for first in [
        vec![says(&["Parfait. ", "C'est fait."])],
        vec![calls(&[("reminders.list", "{}")]), says(&[CLAIM])],
    ] {
        let mut script = first;
        script.push(calls(&[("reminders.list", "{}")]));
        script.push(says(&[question]));
        let (said, _) = turn(script).await;
        assert!(
            said.ends_with(&format!(
                "{question}\nEn fait, rien n'a été fait pour l'instant."
            )),
            "{said}"
        );
    }
}

/// What it read tells of changes nobody asked Jarvis for.
#[tokio::test]
async fn a_change_read_then_a_look_is_true() {
    for heard in [
        "Le rappel « Pain » a été supprimé hier. Je vais essayer de voir les autres.",
        "J'ai noté deux rappels. Je regarde aussi les autres.",
    ] {
        let answer = "Tu n'en as pas d'autre.";
        let (said, asked) = turn(vec![
            calls(&[("reminders.list", "{}")]),
            says(&[heard]),
            calls(&[("reminders.list", r#"{"all":true}"#)]),
            says(&[answer]),
        ])
        .await;
        assert_eq!((said, asked), (format!("{heard}\n{answer}"), 4));
    }
}

/// It did look, as it said.
#[tokio::test]
async fn a_look_announced_then_made_by_the_second_try_is_true() {
    let answer = "Tu as un rappel : « Pain ».";
    for first in [
        vec![says(&["D'accord. ", "Je regarde tes rappels."])],
        vec![
            calls(&[("reminders.list", "{}")]),
            says(&["La liste est cachée. Je vais essayer de l'ouvrir."]),
        ],
    ] {
        let mut script = first;
        script.push(calls(&[("reminders.list", "{}")]));
        script.push(says(&[answer]));
        let (said, _) = turn(script).await;
        assert!(said.ends_with(answer), "{said}");
    }
}
