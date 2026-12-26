use jarvis_protocol::{PluginId, ToolCall, ToolCallId, ToolContent};

use super::{Repeats, fingerprint, tries};

/// One call, under the model's id `id`.
fn call(id: &str, tool: &str, arguments: &str) -> (String, ToolCall) {
    let call = ToolCall {
        id: ToolCallId::new(id),
        plugin_id: PluginId::new("jarvis.files"),
        tool: tool.to_owned(),
        arguments: serde_json::from_str(arguments).unwrap(),
        decision: None,
        summary: None,
        label: None,
    };
    (id.to_owned(), call)
}

/// Counts an answer of one call, which gave `result`, or failed with none.
fn answer(repeats: &mut Repeats, tool: &str, arguments: &str, result: Option<u64>) -> bool {
    let done: Vec<(String, u64)> = result
        .map(|digest| ("m0".to_owned(), digest))
        .into_iter()
        .collect();
    repeats.note(tries(&[call("m0", tool, arguments)]), &done, &[])
}

#[test]
fn the_fourth_same_result_in_a_row_ends_the_turn() {
    let mut repeats = Repeats::default();
    for _ in 0..3 {
        assert!(!answer(&mut repeats, "files.search", "{}", Some(1)));
    }
    assert!(answer(&mut repeats, "files.search", "{}", Some(1)));
}

#[test]
fn the_third_failure_in_a_row_ends_the_turn() {
    let mut repeats = Repeats::default();
    for _ in 0..2 {
        assert!(!answer(&mut repeats, "files.search", "{}", None));
    }
    assert!(answer(&mut repeats, "files.search", "{}", None));
}

#[test]
fn another_result_arguments_or_tool_start_the_count_again() {
    let others = [
        ("files.search", r#"{"q":"a"}"#, Some(2)),
        ("files.search", r#"{"q":"b"}"#, Some(1)),
        ("files.list", r#"{"q":"a"}"#, Some(1)),
        ("files.search", r#"{"q":"a"}"#, None),
    ];
    for (tool, arguments, result) in others {
        let mut repeats = Repeats::default();
        let same = |repeats: &mut Repeats| answer(repeats, "files.search", r#"{"q":"a"}"#, Some(1));
        for _ in 0..3 {
            assert!(!same(&mut repeats));
        }
        assert!(!answer(&mut repeats, tool, arguments, result));
        for _ in 0..3 {
            assert!(!same(&mut repeats), "after {tool} {arguments} {result:?}");
        }
        assert!(same(&mut repeats));
    }
}

#[test]
fn a_success_starts_the_count_of_failures_again() {
    let mut repeats = Repeats::default();
    for result in [None, None, Some(1), None, None] {
        assert!(!answer(&mut repeats, "files.search", "{}", result));
    }
    assert!(answer(&mut repeats, "files.search", "{}", None));
}

#[test]
fn the_order_of_the_keys_does_not_count() {
    let mut repeats = Repeats::default();
    assert!(!answer(
        &mut repeats,
        "files.search",
        r#"{"a":1,"b":2}"#,
        None
    ));
    assert!(!answer(
        &mut repeats,
        "files.search",
        r#"{"b":2,"a":1}"#,
        None
    ));
    assert!(answer(
        &mut repeats,
        "files.search",
        r#"{"a":1,"b":2}"#,
        None
    ));
}

#[test]
fn identical_calls_of_one_answer_are_one_try() {
    let mut repeats = Repeats::default();
    let twins = || {
        tries(&[
            call("m0", "files.search", "{}"),
            call("m1", "files.search", "{}"),
            call("m2", "files.search", "{}"),
        ])
    };
    assert!(!repeats.note(twins(), &[], &[]));
    assert!(!repeats.note(twins(), &[], &[]));
    assert!(repeats.note(twins(), &[], &[]));
}

#[test]
fn a_try_succeeds_when_one_of_its_twins_does() {
    let mut repeats = Repeats::default();
    let twins = || {
        tries(&[
            call("m0", "files.search", "{}"),
            call("m1", "files.search", "{}"),
        ])
    };
    let done = [("m1".to_owned(), 1)];
    for _ in 0..3 {
        assert!(!repeats.note(twins(), &done, &[]));
    }
    assert!(repeats.note(twins(), &done, &[]));
}

#[test]
fn a_call_waiting_for_its_tool_to_load_does_not_count() {
    let mut repeats = Repeats::default();
    let held = tries(&[call("m0", "files.search", "{}")]);
    assert!(!repeats.note(held, &[], &["m0".to_owned()]));
    assert!(!answer(&mut repeats, "files.search", "{}", None));
    assert!(!answer(&mut repeats, "files.search", "{}", None));
    assert!(answer(&mut repeats, "files.search", "{}", None));
}

#[test]
fn two_images_under_one_text_are_two_results() {
    let image = |data: &str| {
        [ToolContent::Image {
            mime_type: "image/png".to_owned(),
            data: data.to_owned(),
        }]
    };
    assert_eq!(
        fingerprint("seen", &image("AAA")),
        fingerprint("seen", &image("AAA"))
    );
    assert_ne!(
        fingerprint("seen", &image("AAA")),
        fingerprint("seen", &image("BBB"))
    );
}
