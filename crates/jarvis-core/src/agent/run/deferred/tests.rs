use jarvis_protocol::ToolCallId;

use super::{
    CORE_PLUGIN, ChatMessage, Deferred, HashMap, INDEX_LINE, PluginId, TOOLS_LOAD, ToolCall,
    ToolResult, ToolSpec, estimated_tokens, index_line, json, load_spec, share, tool_tokens,
};

/// A tool of `owner` whose description takes about `tokens` tokens.
fn spec(name: &str, tokens: usize) -> ToolSpec {
    ToolSpec {
        name: name.to_owned(),
        description: format!("Does {name}. {}", "d".repeat(tokens * 3)),
        input_schema: json!({ "type": "object" }),
    }
}

/// `count` tools of the connection `mcp:linear`, then `files.read` of a
/// plugin and `ui.show` of the core, with their owners.
fn offered(count: usize, tokens: usize) -> (HashMap<String, PluginId>, Vec<ToolSpec>) {
    let mut owners = HashMap::new();
    let mut specs = Vec::new();
    for n in 0..count {
        let name = format!("linear_{n}");
        owners.insert(name.clone(), PluginId::new("mcp:linear"));
        specs.push(spec(&name, tokens));
    }
    owners.insert("files.read".to_owned(), PluginId::new("jarvis.files"));
    specs.push(spec("files.read", 50));
    owners.insert("ui.show".to_owned(), PluginId::new(CORE_PLUGIN));
    specs.push(spec("ui.show", 50));
    (owners, specs)
}

fn names(specs: &[ToolSpec]) -> Vec<&str> {
    specs.iter().map(|spec| spec.name.as_str()).collect()
}

fn load_call(tools: &[&str]) -> ToolCall {
    ToolCall {
        id: ToolCallId::new("t1.1"),
        plugin_id: PluginId::new(CORE_PLUGIN),
        tool: TOOLS_LOAD.to_owned(),
        arguments: json!({ "tools": tools }),
        decision: None,
        summary: None,
        label: None,
    }
}

fn text(result: &ToolResult) -> String {
    super::super::super::calls::result_text(result)
}

#[test]
fn connections_within_a_tenth_of_the_context_are_sent_whole() {
    // 5 × about 500 tokens: under 3,276.
    let (mut owners, specs) = offered(5, 500);
    let all = specs.clone();
    let (kept, deferred) = Deferred::split(&mut owners, specs, 32_768, 12_000);
    assert_eq!(kept, all);
    assert_eq!(deferred.specs.len(), 0);
    assert!(!owners.contains_key(TOOLS_LOAD));
}

#[test]
fn connections_past_a_tenth_wait_for_tools_load_and_the_rest_stays() {
    let (mut owners, specs) = offered(81, 500);
    let (kept, deferred) = Deferred::split(&mut owners, specs, 32_768, 12_000);
    assert_eq!(names(&kept), ["files.read", "ui.show", TOOLS_LOAD]);
    assert_eq!(deferred.specs.len(), 81);
    assert_eq!(owners.get(TOOLS_LOAD), Some(&PluginId::new(CORE_PLUGIN)));
    // The owners still know the deferred tools: a call to one is read.
    assert_eq!(owners.get("linear_0"), Some(&PluginId::new("mcp:linear")));
    let index = &kept[2];
    assert!(
        tool_tokens(index) <= share(32_768),
        "{}",
        tool_tokens(index)
    );
    assert!(
        index.description.contains("linear_80"),
        "{}",
        index.description
    );
}

#[test]
fn the_index_gives_a_line_then_names_then_as_many_names_as_fit() {
    let tools: Vec<ToolSpec> = (0..3).map(|n| spec(&format!("linear_{n}"), 10)).collect();
    let full = load_spec(&tools, 1_000);
    assert!(
        full.description.contains("linear_0: Does linear_0\n"),
        "{}",
        full.description
    );

    // Room for the names, not for their lines.
    let names_only = load_spec(&tools, 50);
    assert!(
        names_only
            .description
            .ends_with("linear_0\nlinear_1\nlinear_2\n"),
        "{}",
        names_only.description
    );

    // Room for the head and one name.
    let head =
        estimated_tokens(&full.description[..full.description.find("linear_0").unwrap_or(0)]);
    let cut = load_spec(&tools, head + 3);
    assert!(
        cut.description.contains("linear_0\n"),
        "{}",
        cut.description
    );
    assert!(
        cut.description.ends_with("and 2 more.\n"),
        "{}",
        cut.description
    );
}

#[test]
fn a_line_of_the_index_is_the_first_sentence_cut_on_a_character() {
    let mut tool = spec("t", 0);
    tool.description = "\n  Crée un ticket. Puis le reste.".to_owned();
    assert_eq!(index_line(&tool), "t: Crée un ticket\n");
    tool.description = "é".repeat(100);
    let line = index_line(&tool);
    assert!(line.len() <= "t: \n".len() + INDEX_LINE, "{line}");
    tool.description = String::new();
    assert_eq!(index_line(&tool), "t\n");
}

#[test]
fn a_loaded_tool_joins_the_request_once() {
    let (mut owners, specs) = offered(81, 500);
    let (mut kept, deferred) = Deferred::split(&mut owners, specs, 32_768, 12_000);
    deferred.set_room(12_000, &kept);
    let result = deferred.load(&load_call(&["linear_3", "linear_7", "nope"]));
    assert_eq!(
        text(&result),
        "Loaded: linear_3, linear_7. No such tool: nope."
    );
    assert!(deferred.add_asked(&mut kept));
    assert!(names(&kept).ends_with(&["linear_3", "linear_7"]));
    // Asked again: already in, nothing added.
    deferred.load(&load_call(&["linear_3"]));
    assert!(!deferred.add_asked(&mut kept));
}

/// The plugins' tools took the whole share, and no mail could be read
/// (JAR-488).
#[test]
fn a_tool_loads_when_the_other_tools_fill_their_share() {
    let (mut owners, specs) = offered(81, 500);
    let (mut kept, deferred) = Deferred::split(&mut owners, specs, 32_768, 12_000);
    let full: usize = kept.iter().map(tool_tokens).sum();
    deferred.set_room(full, &kept);
    assert_eq!(
        text(&deferred.load(&load_call(&["linear_3"]))),
        "Loaded: linear_3."
    );
    assert!(deferred.add_asked(&mut kept));
}

#[test]
fn a_load_past_the_room_left_says_so_and_adds_nothing() {
    let (mut owners, specs) = offered(81, 500);
    let (mut kept, deferred) = Deferred::split(&mut owners, specs, 32_768, 12_000);
    let full: usize = kept.iter().map(tool_tokens).sum();
    // The reserve, a tenth of the context, holds 6 tools of about 500.
    deferred.set_room(full, &kept);
    let many: Vec<String> = (10..20).map(|n| format!("linear_{n}")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    let partly = text(&deferred.load(&load_call(&many)));
    assert!(partly.contains("No room left for: "), "{partly}");
    deferred.add_asked(&mut kept);
    deferred.set_room(full, &kept);
    let result = deferred.load(&load_call(&["linear_3"]));
    assert_eq!(result.outcome, jarvis_protocol::ToolOutcome::Failed);
    assert!(text(&result).contains("no room left"), "{}", text(&result));
    let unknown = deferred.load(&load_call(&["nope"]));
    assert!(
        text(&unknown).contains("no such tool"),
        "{}",
        text(&unknown)
    );
}

#[test]
fn a_deferred_tool_called_unloaded_is_loaded_not_run() {
    let (mut owners, specs) = offered(81, 500);
    let (mut kept, deferred) = Deferred::split(&mut owners, specs, 32_768, 12_000);
    deferred.set_room(12_000, &kept);
    let call = |tool: &str| {
        (
            format!("m-{tool}"),
            ToolCall {
                tool: tool.to_owned(),
                plugin_id: PluginId::new("mcp:linear"),
                ..load_call(&[])
            },
        )
    };
    let (run, held, loading) = deferred.hold(vec![call("files.read"), call("linear_5")]);
    assert_eq!(loading, ["m-linear_5"]);
    assert_eq!(run.len(), 1);
    assert_eq!(run[0].1.tool, "files.read");
    assert!(matches!(&held[..], [ChatMessage::Tool { call_id, text }]
        if call_id == "m-linear_5" && text.ends_with("comes with the next request.")));
    assert!(deferred.add_asked(&mut kept));
    // Loaded: the next call of it runs.
    let (run, held, _) = deferred.hold(vec![call("linear_5")]);
    assert_eq!(run.len(), 1);
    assert_eq!(held.len(), 0);
}

#[test]
fn restore_sent_keeps_already_loaded_and_newly_asked_tools_across_a_refresh() {
    let (mut owners, specs) = offered(81, 500);
    let (mut kept, previous) = Deferred::split(&mut owners, specs, 32_768, 12_000);
    previous.set_room(12_000, &kept);
    previous.load(&load_call(&["linear_3"]));
    assert!(previous.add_asked(&mut kept));
    // Asked in the same step as `plugins.enable`, not added to `kept` yet.
    previous.load(&load_call(&["linear_7"]));

    let (mut owners, specs) = offered(81, 500);
    let (mut refreshed, next) = Deferred::split(&mut owners, specs, 32_768, 12_000);
    next.set_room(12_000, &refreshed);
    next.restore_sent(&previous, &mut refreshed);
    assert!(names(&refreshed).contains(&"linear_3"));
    assert!(names(&refreshed).contains(&"linear_7"));
}

/// Four tools of 500 tokens given for the request, which fill the room.
fn given() -> (Vec<ToolSpec>, Deferred) {
    let (mut owners, specs) = offered(81, 500);
    let (mut kept, deferred) = Deferred::split(&mut owners, specs, 32_768, 12_000);
    deferred.loads.lock().room = 2_200;
    let close = ["linear_1", "linear_2", "linear_3", "linear_4"].map(str::to_owned);
    deferred.preload(&close, &mut kept);
    assert!(close.iter().all(|name| names(&kept).contains(&&**name)));
    (kept, deferred)
}

#[test]
fn a_tool_the_model_asks_takes_the_place_of_the_farthest_one_given() {
    let (mut kept, deferred) = given();
    let result = deferred.load(&load_call(&["linear_9"]));
    assert!(text(&result).starts_with("Loaded: linear_9"), "{result:?}");
    assert!(deferred.add_asked(&mut kept));
    let names = names(&kept);
    assert!(names.contains(&"linear_9") && !names.contains(&"linear_4"));
    assert!(names.contains(&"linear_1") && names.contains(&"linear_3"));
    // The one that left can be asked again.
    deferred.load(&load_call(&["linear_4"]));
    assert!(deferred.add_asked(&mut kept));
    assert_eq!(
        kept.iter().filter(|tool| tool.name == "linear_4").count(),
        1
    );
}

#[test]
fn a_tool_given_and_used_keeps_its_place() {
    let (mut kept, deferred) = given();
    let call = ToolCall {
        tool: "linear_4".to_owned(),
        ..load_call(&[])
    };
    assert_eq!(deferred.hold(vec![("m".to_owned(), call)]).0.len(), 1);
    deferred.load(&load_call(&["linear_9"]));
    assert!(deferred.add_asked(&mut kept));
    let names = names(&kept);
    assert!(names.contains(&"linear_4") && !names.contains(&"linear_3"));
}

#[test]
fn a_tool_called_beside_one_to_load_runs_whatever_their_order() {
    let (_, deferred) = given();
    let call = |tool: &str| {
        let call = ToolCall {
            tool: tool.to_owned(),
            ..load_call(&[])
        };
        (tool.to_owned(), call)
    };
    let (run, _, loading) = deferred.hold(vec![call("linear_9"), call("linear_4")]);
    assert_eq!(loading, ["linear_9"]);
    assert_eq!(run.len(), 1);
    assert_eq!(run[0].0, "linear_4");
}

#[test]
fn no_tool_leaves_for_one_that_would_not_fit_anyway() {
    let (mut owners, mut specs) = offered(81, 500);
    owners.insert("linear_big".to_owned(), PluginId::new("mcp:linear"));
    specs.push(spec("linear_big", 9_000));
    let (mut kept, deferred) = Deferred::split(&mut owners, specs, 32_768, 12_000);
    deferred.loads.lock().room = 2_200;
    deferred.preload(&["linear_1".to_owned()], &mut kept);
    let result = deferred.load(&load_call(&["linear_big"]));
    assert!(text(&result).contains("no room left"), "{result:?}");
    assert!(!deferred.add_asked(&mut kept));
    assert!(names(&kept).contains(&"linear_1"));
}

/// The tools of `owners`, each with one tool of about that many tokens, and
/// the core's `ui.show`.
fn owned(owned: &[(&str, usize)]) -> (HashMap<String, PluginId>, Vec<ToolSpec>) {
    let (mut owners, mut specs) = offered(0, 0);
    owners.remove("files.read");
    specs.remove(0);
    for (owner, tokens) in owned {
        let name = format!("{owner}.tool");
        owners.insert(name.clone(), PluginId::new(*owner));
        specs.push(spec(&name, *tokens));
    }
    (owners, specs)
}

/// The study plugin was left out, though active for the user (JAR-495).
#[test]
fn the_largest_plugin_waits_when_the_definitions_pass_the_share() {
    let (mut owners, specs) = owned(&[("files", 400), ("study", 600), ("web", 200)]);
    let (kept, deferred) = Deferred::split(&mut owners, specs, 32_768, 900);
    assert_eq!(
        names(&kept),
        ["ui.show", "files.tool", "web.tool", TOOLS_LOAD]
    );
    assert!(kept.iter().map(tool_tokens).sum::<usize>() <= 900);
    assert!(kept[3].description.contains("study.tool: Does study.tool"));

    // It can still be used, past the share that the others fill.
    assert!(owners.contains_key("study.tool"));
    deferred.set_room(900, &kept);
    let loaded = text(&deferred.load(&load_call(&["study.tool"])));
    assert!(loaded.starts_with("Loaded: study.tool."), "{loaded}");
}

#[test]
fn nothing_waits_when_all_fits_and_the_core_always_stays() {
    let sizes = [("files", 400), ("study", 600), ("mcp:linear", 200)];
    let (mut owners, specs) = owned(&sizes);
    let all = specs.clone();
    let (kept, _) = Deferred::split(&mut owners, specs, 32_768, 1_500);
    assert_eq!(kept, all);

    // No share at all: every plugin waits, a small connection too.
    let (mut owners, specs) = owned(&sizes);
    let (kept, deferred) = Deferred::split(&mut owners, specs, 32_768, 0);
    assert_eq!(names(&kept), ["ui.show", TOOLS_LOAD]);
    assert_eq!(deferred.specs.len(), 3);
}

#[test]
fn a_plugin_waits_too_when_the_connections_waiting_is_not_enough() {
    let (mut owners, specs) = owned(&[("files", 400), ("study", 600), ("mcp:linear", 4_000)]);
    let (kept, _) = Deferred::split(&mut owners, specs, 32_768, 900);
    assert_eq!(names(&kept), ["ui.show", "files.tool", TOOLS_LOAD]);
}

#[test]
fn a_context_above_32k_defers_tools_as_32k_does() {
    assert_eq!(share(262_144), share(32_768));
    assert!(share(8_192) < share(32_768));
}
