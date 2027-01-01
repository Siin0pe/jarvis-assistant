use crate::names::OFFERED;

use super::*;

#[cfg(test)]
#[path = "../../../../crates/jarvis-protocol/tests/support/descriptions.rs"]
mod descriptions;

#[test]
fn the_tools_are_those_offered_and_their_arguments_are_strict() {
    let names: Vec<String> = specs().into_iter().map(|spec| spec.name).collect();
    assert_eq!(names, OFFERED);
    assert!(arguments::<Search>(&json!({ "folder": "junk" })).is_err());
    assert!(arguments::<Read>(&json!({ "messageId": "1", "raw": true })).is_err());
    assert!(arguments::<Mail>(&json!({ "subject": "s", "body": "b", "send": true })).is_err());
}

#[test]
fn only_a_refusal_before_or_by_graph_says_a_mail_never_left() {
    let status = |code: u16| GraphError::Status(StatusCode::from_u16(code).unwrap());
    for err in [status(302), status(400), status(403), status(429)] {
        assert!(never_left(&err), "{err}");
    }
    for err in [GraphError::NoAnswer, status(408), status(500), status(504)] {
        assert!(!never_left(&err), "{err}");
    }
}

#[test]
fn a_search_keeps_its_quotes_inside_its_quotes() {
    assert_eq!(quoted("from:paul"), "\"from:paul\"");
    assert_eq!(quoted(r#"a "b\ c"#), r#""a \"b\\ c""#);
}

#[test]
fn a_recipient_is_one_address() {
    for one in [
        "paul@example.com",
        "Paul <paul@example.com>",
        "'Paul@example.com' <paul@example.com>",
    ] {
        assert!(recipients("to", &[one.to_owned()]).is_ok(), "{one}");
    }
    for wrong in [
        "Paul",
        "a@example.com, b@example.com",
        "A <a@example.com>, B <b@example.com>",
    ] {
        let refusal = recipients("to", &[wrong.to_owned()]).err().unwrap();
        assert!(!refusal.contains(wrong), "{refusal}");
    }
    let wrong_type = arguments::<Mail>(&json!({ "to": "x@example.com" }));
    assert!(!wrong_type.err().unwrap().contains("x@example.com"));
}

#[test]
fn no_description_quotes_a_user_or_orders_another_tool() {
    for spec in specs().into_iter().chain(crate::calendar::specs()) {
        descriptions::assert_described(&json!(spec));
    }
}
