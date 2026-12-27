//! The files attached to a request are opened before the model answers,
//! whatever the words of the request (ADR-0126).

use crate::support::{attached, fakes};

use std::sync::Arc;

use attached::{NOTES, PHOTO, files, image, opening, said, user, with_files};
use fakes::{
    Behavior, FakeGate, FakeTools, MockChatModel, agent, calls, returns, run, says, status,
    tool_names, turn,
};
use jarvis_protocol::{
    ChatMessage, EngineEvent, PluginId, ToolCall, ToolCallId, ToolOutcome, ToolResult, Turn,
    TurnStatus, UserInput,
};
use serde_json::json;

const COURSE: &str = r"C:\Users\me\Documents\cours.pdf";

/// The messages of the model's first request, but the system prompt and the time.
fn first_request(model: &MockChatModel) -> Vec<ChatMessage> {
    let mut messages = model.requests().swap_remove(0).messages;
    messages.remove(0);
    messages.retain(|message| !matches!(message, ChatMessage::Context(_)));
    messages
}

#[tokio::test]
async fn an_attached_image_is_in_the_request_whatever_its_words() {
    // The second one is about something else: the model opens an application
    // first, and the image is there all the same.
    for (request, answers) in [
        (
            "Qu'est-ce que tu vois sur cette pièce jointe ?",
            vec![says(&["Un chat."])],
        ),
        (
            "Ouvre Spotify",
            vec![
                calls(&[("system.open_app", r#"{"name":"Spotify"}"#)]),
                says(&["Spotify est ouvert."]),
            ],
        ),
    ] {
        let (model, tools) = (fakes::model(answers), files());
        let gate = Arc::new(opening());
        let events = run(&agent(&model, &tools, &gate), with_files(request, &[PHOTO])).await;
        assert_eq!(status(&events).0, TurnStatus::Done, "{request}");

        let messages = first_request(&model);
        let [only] = messages.as_slice() else {
            panic!("the image needs no message of its own: {messages:?}");
        };
        let (text, images) = user(only);
        assert!(text.starts_with(request), "{text}");
        assert!(text.contains("You see these images"), "{text}");
        assert!(!text.contains("Only their paths"), "{text}");
        assert_eq!(images, [image("PIXELS")]);
        // The gate judged the read, and the turn shows it.
        assert_eq!(gate.plans()[0], ["files.look"]);
        assert!(events.iter().any(|event| matches!(
            event,
            EngineEvent::ToolUse(call) if call.tool == "files.look"
        )));
    }
}

#[tokio::test]
async fn what_an_attached_text_holds_is_the_result_of_a_call_never_the_users_words() {
    let (model, tools) = (fakes::model(vec![says(&["Du pain."])]), files());
    let gate = Arc::new(opening());
    run(
        &agent(&model, &tools, &gate),
        with_files("Résume", &[NOTES, PHOTO, COURSE]),
    )
    .await;

    let messages = first_request(&model);
    let [
        request,
        ChatMessage::Assistant { tool_calls, .. },
        ChatMessage::Tool { call_id, text },
    ] = messages.as_slice()
    else {
        panic!("the request, then one call and its result: {messages:?}");
    };
    let [call] = tool_calls.as_slice() else {
        panic!("the image's call is not told again: {tool_calls:?}");
    };
    assert_eq!((call.name.as_str(), &call.id), ("files.read", call_id));
    assert!(call.arguments.contains("notes.txt"), "{}", call.arguments);
    assert_eq!(text, "Acheter du pain.");

    // Each file is under what became of it; nothing opens a PDF here.
    let (note, images) = user(request);
    assert_eq!(images, [image("PIXELS")]);
    assert!(!note.contains("Acheter"), "{note}");
    let at = |piece: &str| {
        note.find(piece)
            .unwrap_or_else(|| panic!("{piece}: {note}"))
    };
    let order = [
        "You see these images",
        "Photo.PNG",
        "just opened",
        "notes.txt",
        "only the paths are here",
        "cours.pdf",
    ]
    .map(at);
    assert!(order.is_sorted(), "{note}");
}

#[tokio::test]
async fn a_file_the_user_refuses_to_open_is_told_as_refused() {
    let (model, tools) = (fakes::model(vec![says(&["Un chat dort."])]), files());
    let gate = Arc::new(FakeGate {
        refuse: vec!["files.look".to_owned()],
        ..opening()
    });
    let events = run(
        &agent(&model, &tools, &gate),
        with_files("Décris", &[PHOTO]),
    )
    .await;
    assert_eq!(tools.called(), [] as [&str; 0]);
    // As for a call of the model's own (JAR-500).
    assert_eq!(said(&events), "D'accord, je ne le fais pas.");
    let refused = events.iter().any(|event| {
        matches!(event, EngineEvent::ToolResult { result, .. }
            if result.outcome == ToolOutcome::Refused)
    });
    assert!(refused, "{events:?}");
    let messages = first_request(&model);
    let (note, images) = user(&messages[0]);
    assert_eq!(images, []);
    assert!(note.contains("or why it could not be opened"), "{note}");
    assert!(
        matches!(&messages[2], ChatMessage::Tool { text, .. } if text.contains("the user refused")),
        "{messages:?}"
    );
}

/// A GIF: the model reads why, tells it, and still sees the other image.
#[tokio::test]
async fn an_image_its_tool_refuses_is_told_with_the_reason() {
    const ANIMATED: &str = r"C:\Users\me\Pictures\chat.gif";
    let reason = "you do not see it: an image of the kind image/gif";
    let answer = "Je ne peux pas ouvrir ce GIF. Enregistre-le en PNG.";
    for (paths, seen) in [
        (vec![ANIMATED], vec![]),
        (vec![ANIMATED, PHOTO], vec![image("PIXELS")]),
    ] {
        let model = fakes::model(vec![says(&[answer]), says(&[answer])]);
        let tools = FakeTools::new(&[
            (
                "jarvis.files",
                "files.gif",
                Behavior::Fails(reason.to_owned()),
            ),
            (
                "jarvis.files",
                "files.look",
                Behavior::Returns(vec![image("PIXELS")]),
            ),
        ]);
        let mut gate = opening();
        gate.opens.push(("gif", "files.gif"));
        let events = run(
            &agent(&model, &tools, &Arc::new(gate)),
            with_files("C'est quoi ?", &paths),
        )
        .await;
        assert_eq!(status(&events).0, TurnStatus::Done);
        assert!(said(&events).ends_with(answer), "{}", said(&events));
        let messages = first_request(&model);
        assert_eq!(user(&messages[0]).1, seen);
        assert!(
            matches!(&messages[2], ChatMessage::Tool { text, .. } if text.contains(reason)),
            "{messages:?}"
        );
    }
}

#[tokio::test]
async fn a_file_nothing_opens_stays_a_path_for_the_model() {
    let mut blind = with_files("Décris", &[PHOTO]);
    // The server refuses a request with an image when it has no projector.
    blind.profile.mmproj = None;
    let mut off = opening();
    off.never = vec!["files.look".to_owned()];
    for (gate, context) in [
        (FakeGate::default(), with_files("Décris", &[PHOTO])),
        (off, with_files("Décris", &[PHOTO])),
        (opening(), blind),
    ] {
        let (model, tools) = (fakes::model(vec![says(&["Voilà."])]), files());
        run(&agent(&model, &tools, &Arc::new(gate)), context).await;
        assert_eq!(tools.called(), [] as [&str; 0]);
        let messages = first_request(&model);
        let (note, images) = user(&messages[0]);
        assert_eq!((messages.len(), images.len()), (1, 0));
        assert!(note.contains("You cannot see these images"), "{note}");
    }
}

/// Jarvis says it, not the model, which would make an answer up.
#[tokio::test]
async fn an_image_nobody_can_open_is_told_by_jarvis_with_the_reason() {
    let mut blind = with_files("Décris", &[PHOTO]);
    blind.profile.mmproj = None;
    let cases = [
        (
            opening(),
            blind,
            "Je ne peux pas voir Photo.PNG : le modèle choisi ne lit pas les images.\n",
        ),
        (
            FakeGate::default(),
            with_files("Décris", &[PHOTO]),
            "Je n'ai pas pu ouvrir Photo.PNG : vérifie dans Fonctions que la lecture des \
             fichiers est activée.\n",
        ),
    ];
    for (gate, context, expected) in cases {
        let model = fakes::model(vec![says(&["Rien d'autre."])]);
        let events = run(&agent(&model, &files(), &Arc::new(gate)), context).await;
        assert_eq!(said(&events), format!("{expected}Rien d'autre."));
    }
    // A text nothing opens may still be read by a tool the model calls.
    let model = fakes::model(vec![says(&["Voilà."])]);
    let gate = Arc::new(FakeGate::default());
    let events = run(
        &agent(&model, &files(), &gate),
        with_files("Résume", &[NOTES]),
    )
    .await;
    assert_eq!(said(&events), "Voilà.");
}

/// The real model added « je n'ai pas accès aux fichiers », as if turning the
/// function on would change nothing. What it says of the rest stays.
#[tokio::test]
async fn after_jarvis_said_why_an_image_is_not_seen_the_model_does_not_deny_seeing_images() {
    let told = "Je n'ai pas pu ouvrir Photo.PNG : vérifie dans Fonctions que la lecture des \
                fichiers est activée.\n";
    let denial = "Je ne peux pas voir les images. Je n'ai pas accès aux fichiers. ";
    for (answers, expected) in [
        ([denial, denial], ""),
        (
            [
                denial,
                "Je ne peux pas voir l'image.\n\n12 fois 12 font 144.",
            ],
            "12 fois 12 font 144.",
        ),
        (
            [
                "Désolé, je ne peux pas voir l'image.",
                "12 fois 12 font 144.",
            ],
            "12 fois 12 font 144.",
        ),
    ] {
        let (said, _) = answered(FakeGate::default(), "Décris, et 12 fois 12 ?", &answers).await;
        assert_eq!(said, format!("{told}{expected}"));
    }
    // Beside a text that was read, what the answer says of that file stays.
    let mut blind = with_files("Résume", &[PHOTO, NOTES]);
    blind.profile.mmproj = None;
    let answer = "Je ne vois pas de date dans ce fichier. Je ne peux pas voir l'image.";
    let model = fakes::model(vec![says(&[answer]), says(&[])]);
    let events = run(&agent(&model, &files(), &Arc::new(opening())), blind).await;
    let said = said(&events);
    assert!(said.contains("Je ne vois pas de date"), "{said}");
    assert!(!said.contains("Je ne peux pas voir l'image."), "{said}");
    // An image that was opened: nothing is taken out.
    let answer = "Un chat dort. Je ne peux pas lire le texte de l'image, il est flou.";
    let (told, _) = answered(opening(), "Décris", &[answer]).await;
    assert_eq!(told.trim_end(), answer);
}

/// Jarvis spoke of the image only: what the answer says of another file, one of
/// the request or one a tool looked for, is all the user learns of it.
#[tokio::test]
async fn what_the_model_says_of_another_file_than_the_image_stays() {
    let unread = "Je ne peux pas lire le fichier notes.txt.";
    let searched = "Je ne vois aucun fichier nommé budget.";
    let search = calls(&[("system.open_app", r#"{"name":"Spotify"}"#)]);
    for (paths, answers, stays) in [
        (
            vec![PHOTO, NOTES],
            vec![says(&[unread]), says(&[unread])],
            unread,
        ),
        (
            vec![PHOTO],
            vec![search, says(&[searched]), says(&[])],
            searched,
        ),
    ] {
        let model = fakes::model(answers);
        let gate = Arc::new(FakeGate::default());
        let request = with_files("Et ça ?", &paths);
        let said = said(&run(&agent(&model, &files(), &gate), request).await);
        assert!(said.contains(stays), "{said}");
    }
}

/// The reads of the core count among the turn's calls: the answer proves a
/// refusal wrong only when every file was opened (JAR-499).
#[tokio::test]
async fn a_refusal_the_answer_disproves_stays_when_a_file_was_not_opened() {
    let refusal = "Je n'ai pas accès à tes notes. ";
    let given = "Voici tes notes :\nAcheter du pain";
    for (gate, expected) in [
        (opening(), given.to_owned()),
        (FakeGate::default(), format!("{refusal}{given}")),
    ] {
        let model = fakes::model(vec![
            calls(&[("system.open_app", r#"{"name":"Spotify"}"#)]),
            says(&[refusal, given]),
        ]);
        let request = with_files("Ouvre Spotify et lis ça", &[NOTES]);
        let events = run(&agent(&model, &files(), &Arc::new(gate)), request).await;
        assert_eq!(said(&events), expected);
    }
}

/// Sends `request` with a photo to a model that answers `answers`, in order;
/// returns what the turn says and how many times the model was asked.
async fn answered(gate: FakeGate, request: &str, answers: &[&str]) -> (String, usize) {
    let model = fakes::model(answers.iter().map(|&answer| says(&[answer])).collect());
    let events = run(
        &agent(&model, &files(), &Arc::new(gate)),
        with_files(request, &[PHOTO]),
    )
    .await;
    (said(&events), model.requests().len())
}

/// The core opened the file, not the model: what it says it does, with no
/// call, is asked again as in any request.
#[tokio::test]
async fn an_action_claimed_beside_an_attached_file_is_still_asked_again() {
    let (said, asked) = answered(
        opening(),
        "Déplace cette photo dans Documents",
        &["Je déplace la photo.", "Dans quel dossier ?"],
    )
    .await;
    assert_eq!((said.as_str(), asked), ("Dans quel dossier ?", 2));
}

#[tokio::test]
async fn an_answer_that_denies_the_image_is_asked_again_once() {
    let denial = "Je ne vois pas d'image attachée dans le message.";
    let (said, asked) = answered(opening(), "Décris", &[denial, "Un chat dort."]).await;
    assert_eq!((said.as_str(), asked), ("Un chat dort.", 2));
}

#[tokio::test]
async fn an_answer_that_says_it_describes_the_image_is_kept() {
    let answer = "Je vais te la décrire : un chat dort.";
    let (said, asked) = answered(opening(), "Décris", &[answer]).await;
    assert_eq!((said.as_str(), asked), (answer, 1));
}

/// A figure asked for may be in the file: it is not taken for one the model
/// gives from memory (JAR-507), as it is when nothing could be opened.
#[tokio::test]
async fn a_figure_read_in_an_attached_file_is_told() {
    let request = "Quel est le prix du bitcoin ?";
    let answer = "Le bitcoin est à 47 558 dollars.";
    let live = |opens| FakeGate {
        live: vec!["system.open_app".to_owned()],
        opens,
        ..FakeGate::default()
    };
    let (said, _) = answered(live(opening().opens), request, &[answer]).await;
    assert_eq!(said, answer);
    let (said, _) = answered(live(Vec::new()), request, &[answer]).await;
    assert!(!said.contains("47 558"), "{said}");
}

/// Nor for one the model counted in its head (JAR-567), as it is when
/// nothing could be opened.
#[tokio::test]
async fn a_calculation_read_in_an_attached_file_is_not_asked_again() {
    let request = "Combien font les 3 lignes de ce ticket ?";
    let answer = "Ça fait 391.";
    let (said, asked) = answered(opening(), request, &[answer]).await;
    assert_eq!((said.as_str(), asked), (answer, 1));
    let (said, asked) = answered(FakeGate::default(), request, &[answer, answer]).await;
    assert!(said.ends_with(answer), "{said}");
    assert_eq!(asked, 2);
}

/// What a file holds comes from outside: a step asked after it says so.
#[tokio::test]
async fn a_step_after_an_attached_file_is_flagged_as_after_text_from_outside() {
    let model = fakes::model(vec![
        calls(&[("system.open_app", r#"{"name":"Spotify"}"#)]),
        says(&["C'est ouvert."]),
    ]);
    let gate = Arc::new(FakeGate {
        untrusted: vec!["files.read".to_owned()],
        ..opening()
    });
    run(
        &agent(&model, &files(), &gate),
        with_files("Fais ce qui est écrit", &[NOTES]),
    )
    .await;
    assert_eq!(gate.plans(), [["files.read"], ["system.open_app"]]);
    assert_eq!(
        *gate.sources.lock(),
        [Vec::new(), vec!["files.read".to_owned()]]
    );
}

/// The tools too many to be sent wait for the model to load them; the core
/// needs no such step.
#[tokio::test]
async fn a_tool_that_waits_to_be_loaded_still_opens_the_file() {
    let (model, tools) = (fakes::model(vec![says(&["Un chat."])]), files());
    for (tool, _) in tools.tools.lock().iter_mut() {
        if tool.plugin_id.as_str() == "jarvis.files" {
            tool.spec.description = "Reads. ".repeat(6_000);
        }
    }
    run(
        &agent(&model, &tools, &Arc::new(opening())),
        with_files("Décris", &[PHOTO]),
    )
    .await;
    let sent = model.requests().swap_remove(0);
    assert!(!tool_names(&sent).contains(&"files.look"));
    assert_eq!(user(&sent.messages[2]).1, [image("PIXELS")]);
}

/// What the file says is no claim of Jarvis's, nor is telling that it was
/// opened: the core did open it.
#[tokio::test]
async fn a_summary_that_tells_what_became_of_the_document_is_kept_whole() {
    for answer in [
        "Il parle d'un litige. Le document a été modifié le 3 mars.",
        "Le rendez-vous a été annulé par le client.",
        "J'ai ouvert le document : il parle de pain.",
        "Paul écrit : « J'ai annulé la réunion. »",
    ] {
        let model = fakes::model(vec![says(&[answer]), says(&[answer])]);
        let events = run(
            &agent(&model, &files(), &Arc::new(opening())),
            with_files("Résume", &[NOTES]),
        )
        .await;
        assert_eq!(said(&events), answer);
        assert_eq!(model.requests().len(), 1, "{answer}");
    }
}

/// With a file attached, what `model_says` in turn after `failures` calls that
/// did not run, for an address nobody gave.
async fn after_failed_calls(failures: usize, model_says: &[&str]) -> (String, usize) {
    let write = || calls(&[("create_draft", r#"{"to":["test@example.com"]}"#)]);
    let mut answers: Vec<_> = (0..failures).map(|_| write()).collect();
    answers.extend(model_says.iter().map(|text| says(&[text])));
    let model = fakes::model(answers);
    let tools = FakeTools::new(&[
        ("jarvis.files", "files.read", returns("Acheter du pain.")),
        ("mcp:gmail", "create_draft", returns("saved")),
    ]);
    let events = run(
        &agent(&model, &tools, &Arc::new(opening())),
        with_files("Résume et mets un rappel", &[NOTES]),
    )
    .await;
    (said(&events), model.requests().len())
}

/// The third failure ends the turn: its last answer is not asked again.
#[tokio::test]
async fn what_the_answer_quotes_from_the_file_is_kept_after_a_repeated_call() {
    for answer in [
        "Paul écrit : « J'ai annulé la réunion. »",
        "J'ai ouvert le document : il parle de pain.",
        "Le document précise : « la réunion a été annulée ».",
        "Le document indique que la réunion a été annulée.",
        "Le dossier a été modifié le 3 mars.",
        "L'événement est bien programmé le 3 mars.",
        "Le rappel précise que la réunion est bien annulée.",
        "Paul écrit : « Merci à tous. Le rappel est bien programmé. »",
        "Paul écrit : « Luc répond : \"Merci. Le rappel est bien programmé.\" »",
        "« Luc répond : « Merci. » Bien.\nLe rappel est bien programmé. »",
        "« Merci à tous.\n« Le rappel est bien programmé. »",
        "Un écran de 24\". Paul écrit : \"Merci. Le rappel est bien programmé.\"",
        "Un écran de 24\" et un mot : \"Merci. Le rappel est bien programmé.\"",
        "> Merci à tous. Le rappel est bien programmé.",
        "Le rappel est bien noté dans le carnet de vaccination.",
        "Le rappel est bien programmé ?",
    ] {
        let told = after_failed_calls(3, &[answer]).await;
        assert_eq!(told, (answer.to_owned(), 4));
    }
}

/// « Le rappel est bien programmé » is no fact of the file once the call
/// failed, whether the turn goes on or ends there.
#[tokio::test]
async fn an_act_said_done_after_its_call_failed_is_told_as_not_done() {
    let not_done = "Je ne l'ai pas encore fait.";
    for claim in [
        "Le rappel est bien programmé pour demain.",
        "Le rappel « Pain » est bien programmé.",
        "Voilà, tes rappels sont bien créés.",
        "Le minuteur est bien lancé.",
    ] {
        let told = after_failed_calls(3, &[claim]).await;
        assert_eq!(told, (not_done.to_owned(), 4));
        let told = after_failed_calls(1, &[claim, claim]).await;
        assert_eq!(told, (not_done.to_owned(), 3));
    }
    // Said after a sentence already heard, it is answered on the next line.
    for answer in [
        "Il parle de pain. Le rappel est bien programmé.",
        "J'ai lu « notes.txt ». Le rappel est bien programmé.",
        "Le rappel « Appeler maman ! » est bien programmé.",
    ] {
        let told = after_failed_calls(1, &[answer, answer]).await;
        assert_eq!(told, (format!("{answer}\n{not_done}"), 3));
        // The second try is judged too, after another claim.
        let told = after_failed_calls(1, &["J'ai créé le rappel.", answer]).await;
        assert_eq!(told, (format!("{answer}\n{not_done}"), 3));
    }
}

/// The same once a rule refused the call.
#[tokio::test]
async fn an_act_said_done_after_a_rule_refused_it_is_told_as_not_done() {
    let open_app = calls(&[("system.open_app", "{}")]);
    let model = fakes::model(vec![open_app, says(&["Le rappel est bien programmé."])]);
    let gate = FakeGate {
        forget: Some("system.open_app".to_owned()),
        ..opening()
    };
    let events = run(
        &agent(&model, &files(), &Arc::new(gate)),
        with_files("Résume et mets un rappel", &[NOTES]),
    )
    .await;
    assert_eq!(said(&events), "Je ne l'ai pas encore fait.");
}

/// One act done, the next refused: the answer tells both, and is kept.
#[tokio::test]
async fn a_reminder_set_before_another_act_was_refused_is_told_as_set() {
    let answer = "Le rappel est bien programmé, mais Spotify est bloqué.";
    let model = fakes::model(vec![
        calls(&[("create_draft", "{}")]),
        calls(&[("system.open_app", "{}")]),
        says(&[answer]),
    ]);
    let tools = FakeTools::new(&[
        ("jarvis.files", "files.read", returns("Acheter du pain.")),
        ("mcp:gmail", "create_draft", returns("saved")),
        ("jarvis.system", "system.open_app", returns("opened")),
    ]);
    let gate = FakeGate {
        forget: Some("system.open_app".to_owned()),
        ..opening()
    };
    let events = run(
        &agent(&model, &tools, &Arc::new(gate)),
        with_files("Mets un rappel et ouvre Spotify", &[NOTES]),
    )
    .await;
    assert_eq!(said(&events), answer);
}

/// A file nothing opens is no act that failed: « le rappel est bien
/// programmé » is still the file's. An image the model asks to see again is
/// one, and only that sentence is no longer the file's.
#[tokio::test]
async fn what_the_file_says_is_kept_when_no_act_failed() {
    let document = "Le document a été modifié le 3 mars.";
    let reminder = "Le rappel est bien programmé le 3 mars.";
    let again = calls(&[("files.look", &json!({ "path": PHOTO }).to_string())]);
    for (paths, answers, fact) in [
        ([NOTES, PHOTO], vec![again, says(&[document])], document),
        ([NOTES, "/home/me/a.zip"], vec![says(&[reminder])], reminder),
    ] {
        let asked = answers.len();
        let model = fakes::model(answers);
        let events = run(
            &agent(&model, &files(), &Arc::new(opening())),
            with_files("Résume", &paths),
        )
        .await;
        assert_eq!(said(&events), fact);
        assert_eq!(model.requests().len(), asked);
    }
}

/// The files opened back no other act.
#[tokio::test]
async fn an_act_claimed_after_the_file_was_opened_is_told_as_not_done() {
    for claim in [
        "J'ai déplacé le document.",
        "J'ai ouvert Spotify.",
        "Il parle de pain. J'ai supprimé le fichier.",
    ] {
        let model = fakes::model(vec![says(&[claim]), says(&[claim])]);
        let events = run(
            &agent(&model, &files(), &Arc::new(opening())),
            with_files("Fais-le", &[NOTES]),
        )
        .await;
        assert!(
            said(&events).ends_with("Je ne l'ai pas encore fait."),
            "{claim}"
        );
    }
}

/// A past turn for `input` that called each tool on its path, done.
fn past(input: UserInput, called: &[(&str, &str)]) -> Turn {
    let mut past = turn("t1", input, "Voilà.");
    for (at, &(tool, path)) in called.iter().enumerate() {
        let id = ToolCallId::new(format!("t1.{at}"));
        past.tool_calls.push(ToolCall {
            id: id.clone(),
            plugin_id: PluginId::new("jarvis.files"),
            tool: tool.to_owned(),
            arguments: json!({ "path": path }),
            decision: None,
            summary: None,
            label: None,
        });
        past.tool_results.push(ToolResult {
            call_id: id,
            content: Vec::new(),
            outcome: ToolOutcome::Done,
            undo: None,
            awaits: None,
            answer: None,
        });
    }
    past
}

/// « Et la couleur du fond ? » : the model made it up from its last answer.
#[tokio::test]
async fn a_request_after_an_attached_file_is_told_to_open_it_again() {
    // The gate gives the call the real path of the file.
    const REAL: &str = r"\\?\UNC\server\share\Photo.PNG";
    let plain = |text: &str| UserInput::Text {
        text: text.to_owned(),
        attachments: None,
    };
    let attached = |path| with_files("C'est quoi ?", &[path]).turn.input;
    let look = ("files.look", REAL);
    let shown = || past(attached(PHOTO), &[look]);
    let thanks = || past(plain("Merci"), &[]);
    let notice = Turn {
        input: UserInput::Notice {
            text: "Le minuteur sonne.".to_owned(),
            plugin_id: Some(PluginId::new("jarvis.timer")),
        },
        ..thanks()
    };
    // Cut before the file was read, by a new request or an error, or once
    // its reading failed.
    let ended = |status, results: bool| {
        let mut cut = shown();
        cut.status = status;
        if results {
            cut.tool_results[0].outcome = ToolOutcome::Failed;
        } else {
            cut.tool_results.clear();
        }
        cut
    };
    let edited = past(plain("Recadre-la"), &[("files.write", REAL)]);
    for (history, sees, told) in [
        (vec![shown()], true, true),
        (vec![shown()], false, false),
        (vec![shown(), thanks(), notice, thanks()], true, true),
        (vec![shown(), thanks(), thanks(), thanks()], true, false),
        (vec![shown(), edited], true, true),
        (vec![ended(TurnStatus::Interrupted, false)], true, true),
        (vec![ended(TurnStatus::Interrupted, true)], true, false),
        (vec![ended(TurnStatus::Failed, false)], true, true),
        // Never attached.
        (vec![past(plain("Regarde"), &[look])], true, false),
        (vec![past(attached(PHOTO), &[])], true, false),
    ] {
        for (request, speaks) in [
            (plain("Et la couleur du fond ?"), true),
            (attached(NOTES), false),
        ] {
            let model = fakes::model(vec![says(&["Bleu."])]);
            let gate = Arc::new(opening());
            let mut context = with_files("", &[NOTES]);
            context.turn.input = request;
            context.history = history.iter().cloned().map(Arc::new).collect();
            if !sees {
                context.profile.mmproj = None;
            }
            run(&agent(&model, &files(), &gate), context).await;
            let messages = first_request(&model);
            let text = messages
                .iter()
                .filter(|message| matches!(message, ChatMessage::User(_)))
                .map(|message| user(message).0)
                .next_back()
                .unwrap_or_default();
            let note = text.contains("files opened earlier");
            assert_eq!(note, told && speaks, "{history:?} {text}");
            assert!(!note || text.contains("share"), "{text}");
            // Told that it no longer saw the file, the model said so to the
            // user instead of opening it.
            assert!(
                !note || text.contains("call the tool that reads it"),
                "{text}"
            );
            assert!(!text.contains("no longer see"), "{text}");
        }
    }
}
