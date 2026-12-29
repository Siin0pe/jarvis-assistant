//! An answer that says it acts and calls no tool is asked again once, with a
//! short thinking: only before any tool ran, and only without the
//! user's thinking mode.

use crate::support::fakes;

use fakes::{FakeGate, FakeTools, agent, calls, context, returns, run, says, status};
use jarvis_protocol::{EngineEvent, FinishReason, Lang, RequestedToolCall, Thinking, TurnStatus};

/// The thinking of each request the model got.
fn thinking_of(model: &fakes::MockChatModel) -> Vec<Thinking> {
    model
        .requests()
        .iter()
        .map(|request| request.thinking)
        .collect()
}

/// The tools the turn ran, in order.
fn used(events: &[EngineEvent]) -> Vec<String> {
    events
        .iter()
        .filter_map(|event| match event {
            EngineEvent::ToolUse(call) => Some(call.tool.clone()),
            _ => None,
        })
        .collect()
}

/// Everything the turn shows and says, in order.
fn said(events: &[EngineEvent]) -> String {
    events
        .iter()
        .filter_map(|event| match event {
            EngineEvent::TextDelta(text) => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_claimed_action_with_no_call_is_asked_again_once_with_a_short_thinking() {
    let model = fakes::model(vec![
        says(&["Je vais afficher l'historique."]),
        calls(&[("ui.show", r#"{"view":"history"}"#)]),
        says(&["Voilà."]),
    ]);
    let tools = FakeTools::new(&[]);
    let events = run(
        &agent(&model, &tools, &FakeGate::allowing()),
        context("Montre-moi l'historique.", vec![]),
    )
    .await;

    assert_eq!(used(&events), ["ui.show"]);
    assert_eq!(
        thinking_of(&model),
        [Thinking::Off, Thinking::Budget(32), Thinking::Off],
        "only the second try thinks"
    );
    // The answer that claimed an action is never shown nor said: only the
    // second try's (JAR-413).
    assert_eq!(said(&events), "Voilà.");
    assert_eq!(status(&events).0, TurnStatus::Done);
}

#[tokio::test]
async fn a_claim_asked_again_that_still_calls_nothing_says_it_was_not_done() {
    let model = fakes::model(vec![
        says(&["Je vais regarder ça."]),
        says(&["Je vais regarder ça."]),
    ]);
    let tools = FakeTools::new(&[]);
    let events = run(
        &agent(&model, &tools, &FakeGate::allowing()),
        context("Regarde.", vec![]),
    )
    .await;

    assert_eq!(model.requests().len(), 2, "asked again once, not more");
    assert_eq!(
        said(&events),
        "Je vais regarder ça.\nEn fait, rien n'a été fait pour l'instant."
    );
    assert_eq!(status(&events).0, TurnStatus::Done);
}

#[tokio::test]
async fn a_true_refusal_asked_again_is_said_once_by_its_second_try() {
    let answer = "Je ne peux pas faire ça sans ton accord.";
    let model = fakes::model(vec![says(&[answer]), says(&[answer])]);
    let tools = FakeTools::new(&[]);
    let events = run(
        &agent(&model, &tools, &FakeGate::allowing()),
        context("Fais quelque chose d'impossible.", vec![]),
    )
    .await;

    assert_eq!(model.requests().len(), 2);
    assert_eq!(said(&events), answer);
    assert_eq!(status(&events).0, TurnStatus::Done);
}

#[tokio::test]
async fn a_wrong_first_answer_never_precedes_the_second_trys_call_and_answer() {
    let mut second = fakes::text(&["Je vais afficher l'historique. ", "Je l'affiche."]);
    second.push(fakes::finished(
        FinishReason::ToolCalls,
        vec![RequestedToolCall {
            id: "m0".to_owned(),
            name: "ui.show".to_owned(),
            arguments: r#"{"view":"history"}"#.to_owned(),
        }],
    ));
    let model = fakes::model(vec![
        says(&["Je vais afficher l'historique."]),
        fakes::Answer::Events(second),
        says(&["Voilà."]),
    ]);
    let tools = FakeTools::new(&[]);
    let events = run(
        &agent(&model, &tools, &FakeGate::allowing()),
        context("Montre-moi l'historique.", vec![]),
    )
    .await;

    assert_eq!(used(&events), ["ui.show"]);
    // Nothing of the first answer, which called no tool (JAR-413), and no
    // pre-tool claim from the second try either (ADR-0118): only the answer.
    assert_eq!(said(&events), "Voilà.");
}

#[tokio::test]
async fn a_report_after_a_tool_ran_is_not_asked_again() {
    let model = fakes::model(vec![
        calls(&[("files.search", r#"{"query":"cv"}"#)]),
        says(&["C'est noté, j'ai trouvé ton CV."]),
    ]);
    let tools = FakeTools::new(&[("jarvis.files", "files.search", returns("cv.pdf"))]);
    let events = run(
        &agent(&model, &tools, &FakeGate::allowing()),
        context("Trouve mon CV.", vec![]),
    )
    .await;

    assert_eq!(
        model.requests().len(),
        2,
        "a second try could run the tool twice"
    );
    assert_eq!(used(&events), ["files.search"]);
}

#[tokio::test]
async fn an_answer_that_claims_nothing_is_not_asked_again() {
    let model = fakes::model(vec![says(&["Il est 19 h 30."])]);
    let tools = FakeTools::new(&[]);
    run(
        &agent(&model, &tools, &FakeGate::allowing()),
        context("Quelle heure est-il ?", vec![]),
    )
    .await;
    assert_eq!(thinking_of(&model), [Thinking::Off]);
}

#[tokio::test]
async fn with_the_thinking_mode_on_a_claim_is_denied_and_not_asked_again() {
    let model = fakes::model(vec![says(&["Je vais mettre en pause l'écoute."])]);
    let tools = FakeTools::new(&[]);
    let mut turn = context("Tais-toi.", vec![]);
    turn.thinking = true;
    let events = run(&agent(&model, &tools, &FakeGate::allowing()), turn).await;
    assert_eq!(
        thinking_of(&model),
        [Thinking::Unlimited],
        "it already thought"
    );
    assert_eq!(
        said(&events),
        "Je vais mettre en pause l'écoute.\nEn fait, rien n'a été fait pour l'instant."
    );
}

#[tokio::test]
async fn a_refusal_then_the_tool_shows_only_the_answer_after_the_tool() {
    // « Je n'ai pas accès à ton écran. » then the right answer: the user
    // used to get both, one after the other (JAR-413).
    let model = fakes::model(vec![
        says(&["Je n'ai pas accès à ton écran."]),
        calls(&[("screen.look", "{}")]),
        says(&["Je vois un mail ouvert."]),
    ]);
    let tools = FakeTools::new(&[("jarvis.screen", "screen.look", returns("an image"))]);
    let events = run(
        &agent(&model, &tools, &FakeGate::allowing()),
        context("Regarde mon écran.", vec![]),
    )
    .await;

    assert_eq!(used(&events), ["screen.look"]);
    assert_eq!(said(&events), "Je vois un mail ouvert.");
}

#[tokio::test]
async fn a_past_tense_claim_without_a_tool_is_retried_and_runs_the_tool() {
    let model = fakes::model(vec![
        says(&["Je l'ai donc annulé."]),
        calls(&[("reminders.cancel", r#"{"id":"r1"}"#)]),
        says(&["C'est annulé."]),
    ]);
    let tools = FakeTools::new(&[("jarvis.reminders", "reminders.cancel", returns("cancelled"))]);
    let events = run(
        &agent(&model, &tools, &FakeGate::allowing()),
        context("Annule ce rappel.", vec![]),
    )
    .await;

    assert_eq!(used(&events), ["reminders.cancel"]);
    assert_eq!(
        thinking_of(&model),
        [Thinking::Off, Thinking::Budget(32), Thinking::Off]
    );
    assert_eq!(said(&events), "C'est annulé.");
    assert_eq!(status(&events).0, TurnStatus::Done);
}

#[tokio::test]
async fn a_past_tense_report_after_reminders_cancel_is_not_retried() {
    let model = fakes::model(vec![
        calls(&[("reminders.cancel", r#"{"id":"r1"}"#)]),
        says(&["Je l'ai annulé."]),
    ]);
    let tools = FakeTools::new(&[("jarvis.reminders", "reminders.cancel", returns("cancelled"))]);
    let events = run(
        &agent(&model, &tools, &FakeGate::allowing()),
        context("Annule ce rappel.", vec![]),
    )
    .await;

    assert_eq!(model.requests().len(), 2);
    assert_eq!(used(&events), ["reminders.cancel"]);
    assert_eq!(said(&events), "Je l'ai annulé.");
    assert_eq!(status(&events).0, TurnStatus::Done);
}

#[tokio::test]
async fn a_repeated_past_tense_claim_without_tool_is_followed_by_an_honest_notice() {
    let model = fakes::model(vec![
        says(&["Je l'ai donc annulé."]),
        says(&["J'ai donc annulé le rendez-vous pour dimanche."]),
    ]);
    let tools = FakeTools::new(&[]);
    let events = run(
        &agent(&model, &tools, &FakeGate::allowing()),
        context("Annule ce rappel.", vec![]),
    )
    .await;

    assert_eq!(model.requests().len(), 2);
    assert_eq!(used(&events), Vec::<String>::new());
    assert_eq!(
        said(&events),
        "J'ai donc annulé le rendez-vous pour dimanche.\nEn fait, rien n'a été fait pour l'instant."
    );
    assert_eq!(status(&events).0, TurnStatus::Done);

    let english = fakes::model(vec![
        says(&["I've cancelled the reminder."]),
        says(&["It's done."]),
    ]);
    let mut turn = context("Cancel that reminder.", vec![]);
    turn.turn.lang = Lang::En;
    let events = run(&agent(&english, &tools, &FakeGate::allowing()), turn).await;

    assert_eq!(english.requests().len(), 2);
    assert_eq!(
        said(&events),
        "It's done.\nActually, nothing has been done yet."
    );
    assert_eq!(status(&events).0, TurnStatus::Done);
}

#[tokio::test]
async fn a_claimed_action_followed_by_a_question_is_still_caught() {
    let answer = "Je l'ai annulé. Autre chose ?";
    let model = fakes::model(vec![says(&[answer]), says(&[answer])]);
    let tools = FakeTools::new(&[]);
    let events = run(
        &agent(&model, &tools, &FakeGate::allowing()),
        context("Annule ce rappel.", vec![]),
    )
    .await;

    assert_eq!(model.requests().len(), 2, "asked again");
    assert_eq!(
        said(&events),
        format!("{answer}\nEn fait, rien n'a été fait pour l'instant.")
    );
}

#[tokio::test]
async fn a_second_try_that_answers_honestly_without_claiming_is_kept() {
    let model = fakes::model(vec![
        says(&["Je l'ai donc annulé."]),
        says(&["Quel rappel veux-tu que j'annule ?"]),
    ]);
    let tools = FakeTools::new(&[]);
    let events = run(
        &agent(&model, &tools, &FakeGate::allowing()),
        context("Annule-le.", vec![]),
    )
    .await;

    assert_eq!(model.requests().len(), 2);
    assert_eq!(said(&events), "Quel rappel veux-tu que j'annule ?");
    assert_eq!(status(&events).0, TurnStatus::Done);
}

#[tokio::test]
async fn a_late_action_claim_whose_retry_still_calls_nothing_appends_an_honest_notice() {
    let model = fakes::model(vec![
        says(&["Parfait. ", "C'est fait."]),
        says(&["C'est fait."]),
    ]);
    let tools = FakeTools::new(&[]);
    let events = run(
        &agent(&model, &tools, &FakeGate::allowing()),
        context("Retiens ça.", vec![]),
    )
    .await;

    assert_eq!(model.requests().len(), 2);
    assert_eq!(
        said(&events),
        "Parfait. C'est fait.\nEn fait, rien n'a été fait pour l'instant."
    );
    assert_eq!(status(&events).0, TurnStatus::Done);
}

/// As on the tools bench: the model said it, and nothing changed in the
/// player (JAR-553).
#[tokio::test]
async fn the_music_said_changed_with_no_call_is_asked_again_and_changed() {
    let model = fakes::model(vec![
        says(&["Je remets ", "la chanson précédente."]),
        calls(&[("music.previous", "{}")]),
        says(&["Voilà."]),
    ]);
    let tools = FakeTools::new(&[("jarvis.music", "music.previous", returns("Done."))]);
    let events = run(
        &agent(&model, &tools, &FakeGate::allowing()),
        context("Remets celle d'avant.", vec![]),
    )
    .await;

    assert_eq!(used(&events), ["music.previous"]);
    assert_eq!(said(&events), "Voilà.");
}

/// As on the tools bench: the model said it cannot, with the tool at hand
/// (JAR-553).
#[tokio::test]
async fn the_music_said_impossible_with_no_call_is_asked_again_and_changed() {
    let model = fakes::model(vec![
        says(&[
            "Je ne peux pas changer la musique sur Spotify directement ",
            "car cette fonctionnalité n'est pas disponible.",
        ]),
        calls(&[("music.next", "{}")]),
        says(&["Voilà."]),
    ]);
    let tools = FakeTools::new(&[("jarvis.music", "music.next", returns("Done."))]);
    let events = run(
        &agent(&model, &tools, &FakeGate::allowing()),
        context("Change de musique sur Spotify stp.", vec![]),
    )
    .await;

    assert_eq!(used(&events), ["music.next"]);
    assert_eq!(said(&events), "Voilà.");
}

/// Lost its text to the notice, one time in three in the app.
#[tokio::test]
async fn a_message_written_for_someone_is_said_whole_and_alone() {
    for (request, answer) in [
        (
            "Écris un message pour Paul : la réunion tombe mal, je la reporte à jeudi.",
            "Salut Paul, la réunion tombe mal, je la reporte à jeudi. Dis-moi si ça te va.",
        ),
        (
            "Écris un message pour Paul pour dire que j'annule la réunion.",
            "J'annule la réunion de demain, Paul. Je te recontacte vite.",
        ),
        ("Traduis « I will delete it ».", "Je le supprimerai."),
    ] {
        let model = fakes::model(vec![says(&[answer])]);
        let events = run(
            &agent(&model, &FakeTools::new(&[]), &FakeGate::allowing()),
            context(request, vec![]),
        )
        .await;
        assert_eq!(said(&events), answer);
        assert_eq!(model.requests().len(), 1, "{request}");
    }
}

/// The same message, asked in words the rule does not know: a needless second
/// try, whose text is said.
#[tokio::test]
async fn a_message_taken_for_a_claim_is_still_said() {
    let answer = "J'annule la réunion de demain, Paul.";
    let model = fakes::model(vec![says(&[answer]), says(&[answer])]);
    let events = run(
        &agent(&model, &FakeTools::new(&[]), &FakeGate::allowing()),
        context("Plus court.", vec![]),
    )
    .await;
    assert!(said(&events).starts_with(answer));
}

/// Seen with the application's model: the second try thought, then wrote
/// nothing.
#[tokio::test]
async fn a_second_try_that_writes_nothing_leaves_the_first_answer() {
    for (answer, line) in [
        (
            "Je m'occupe de la déplacer.",
            "\nEn fait, rien n'a été fait pour l'instant.",
        ),
        ("Je ne peux pas déplacer la photo.", ""),
    ] {
        let model = fakes::model(vec![says(&[answer]), says(&[])]);
        let events = run(
            &agent(&model, &FakeTools::new(&[]), &FakeGate::allowing()),
            context("Range la photo dans Images.", vec![]),
        )
        .await;
        assert_eq!(said(&events), format!("{answer}{line}"));
        assert_eq!(model.requests().len(), 2);
    }
}

/// Its first sentence alone claims a text that the next one gives.
#[tokio::test]
async fn a_text_given_after_the_sentence_that_announces_it_is_said_once() {
    let answer = ["Je traduis ta phrase. ", "Le chat dort."];
    let model = fakes::model(vec![says(&answer)]);
    let events = run(
        &agent(&model, &FakeTools::new(&[]), &FakeGate::allowing()),
        context("Traduis « the cat sleeps ».", vec![]),
    )
    .await;
    assert_eq!(said(&events), answer.concat());
    assert_eq!(model.requests().len(), 1);
}

#[tokio::test]
async fn a_pause_said_and_not_made_is_never_heard_before_it_is_judged() {
    let model = fakes::model(vec![
        says(&["Je me tais", ".", "\n"]),
        says(&["Dis-moi quand reprendre."]),
    ]);
    let events = run(
        &agent(&model, &FakeTools::new(&[]), &FakeGate::allowing()),
        context("Tais-toi.", vec![]),
    )
    .await;
    assert_eq!(said(&events), "Dis-moi quand reprendre.");
}
