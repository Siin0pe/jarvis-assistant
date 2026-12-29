//! The user's words go with a call to the reminders, and with no other one
//! (ADR-0180): they check the day and the time the model wrote.

use crate::support::fakes;

use std::sync::Arc;

use fakes::{FakeGate, FakeTools, agent, calls, context, returns, run, says, status};
use jarvis_protocol::TurnStatus;

#[tokio::test]
async fn the_reminders_alone_hear_what_the_user_said() {
    let model = fakes::model(vec![
        calls(&[
            ("reminders.create", r#"{"text":"le chien"}"#),
            ("notes.add", r#"{"text":"le chien"}"#),
        ]),
        says(&["C'est noté."]),
    ]);
    let tools = FakeTools::new(&[
        ("jarvis.reminders", "reminders.create", returns("created")),
        ("jarvis.notes", "notes.add", returns("added")),
    ]);
    let request = "rappelle-moi à quinze heures de sortir le chien";
    let events = run(
        &agent(&model, &tools, &Arc::new(FakeGate::default())),
        context(request, vec![]),
    )
    .await;

    assert_eq!(status(&events).0, TurnStatus::Done);
    assert_eq!(tools.called().len(), 2);
    let heard = tools.heard.lock();
    let [(tool, said)] = heard.as_slice() else {
        unreachable!("one call heard the user: {heard:?}");
    };
    assert_eq!(tool, "reminders.create");
    assert_eq!(said[0].said, request);
}
