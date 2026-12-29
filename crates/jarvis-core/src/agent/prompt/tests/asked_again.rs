//! A request asked again, as the conversation gives it to the model.

use std::sync::Arc;

use jarvis_protocol::{ToolCallId, ToolOutcome, ToolResult};

use super::{
    ChatMessage, EARLIER_ANSWERS, HashMap, Turn, UserInput, assistant, context, conversation,
    text_part, user,
};

const DISKS: &str = "Il reste combien de place sur mes disques ?";
const DISKS_ANSWER: &str = "Il te reste 431 Go.";

/// What follows the system prompt for `request`, after [`DISKS`] whose call
/// ended as `outcome`.
fn after_disks(request: &str, outcome: ToolOutcome) -> Vec<ChatMessage> {
    let mut context = context();
    context.history = vec![Arc::new(Turn {
        input: UserInput::Text {
            attachments: None,
            text: DISKS.to_owned(),
        },
        output: DISKS_ANSWER.to_owned(),
        tool_results: vec![ToolResult {
            call_id: ToolCallId::new("c1"),
            content: Vec::new(),
            outcome,
            undo: None,
            receipt: None,
            awaits: None,
            answer: None,
            names: None,
        }],
        ..context.turn.clone()
    })];
    context.turn.input = UserInput::Text {
        attachments: None,
        text: request.to_owned(),
    };
    let mut messages = conversation(&context, &[], &[], &[], &[], &[], &HashMap::new())
        .unwrap()
        .0
        .messages;
    // The system prompt and the request's context are not the subject here.
    messages.retain(|message| !matches!(message, ChatMessage::System(_) | ChatMessage::Context(_)));
    messages
}

#[test]
fn the_same_request_again_has_no_earlier_answer_to_copy() {
    for request in [DISKS, "il reste combien de place sur mes disques"] {
        assert_eq!(after_disks(request, ToolOutcome::Done), [user(request)]);
    }
}

#[test]
fn a_request_that_takes_up_an_answer_says_it_may_be_out_of_date() {
    // The last two share no word with the turn before (JAR-497).
    for request in ["Et sur le disque D ?", "Et à New York ?", "And in London?"] {
        assert_eq!(
            after_disks(request, ToolOutcome::Done),
            [
                user(DISKS),
                assistant(DISKS_ANSWER),
                ChatMessage::User(vec![text_part(request), text_part(EARLIER_ANSWERS)]),
            ],
        );
    }
}

#[test]
fn a_request_on_something_else_or_with_nothing_read_is_sent_alone() {
    for (request, outcome) in [
        ("Merci !", ToolOutcome::Done),
        ("Et merci !", ToolOutcome::Done),
        ("Et thanks !", ToolOutcome::Done),
        ("Et raconte-moi une blague sur les chats", ToolOutcome::Done),
        ("Quelle est la capitale de l'Australie ?", ToolOutcome::Done),
        // No tool read anything then: nothing is out of date.
        (DISKS, ToolOutcome::Refused),
    ] {
        assert_eq!(
            after_disks(request, outcome),
            [user(DISKS), assistant(DISKS_ANSWER), user(request)]
        );
    }
}
