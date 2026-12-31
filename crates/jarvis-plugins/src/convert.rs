//! From `rmcp`'s types to the protocol's, and back: the tools a server lists,
//! the calls to them and their results.

use std::collections::BTreeMap;

use jarvis_protocol::{
    AccountToken, Awaits, Decision, Lang, Localized, MCP_META_ACCOUNTS, MCP_META_ANSWER,
    MCP_META_ASKED, MCP_META_AWAITS, MCP_META_LANG, MCP_META_NAMES, MCP_META_SAID,
    MCP_META_TURN_ID, MCP_META_UNRUN, SaidResult, SaidTurn, ToolCall, ToolCallId, ToolContent,
    ToolOutcome, ToolResult, ToolSpec, TurnId,
};
use rmcp::model::{
    CallToolRequestParams, CallToolResult, ContentBlock, MetaObject, RequestMetaObject, Tool,
};
use serde_json::Value;

/// A tool as the model sees it.
pub(crate) fn tool_spec(tool: Tool) -> ToolSpec {
    ToolSpec {
        name: tool.name.into_owned(),
        description: tool
            .description
            .map_or_default(std::borrow::Cow::into_owned),
        // Moved out: the tool list owns the only reference.
        input_schema: Value::Object(std::sync::Arc::unwrap_or_clone(tool.input_schema)),
    }
}

/// The `tools/call` request of `call`, with the turn's id (ENF-10) and
/// language (ADR-0169) in `_meta`.
///
/// # Errors
///
/// The text of the error result when the arguments are not a JSON object.
pub(crate) fn call_params(
    turn_id: &TurnId,
    lang: Lang,
    call: &ToolCall,
) -> Result<CallToolRequestParams, String> {
    let arguments = match &call.arguments {
        Value::Object(arguments) => Some(arguments.clone()),
        Value::Null => None,
        _other => return Err("the arguments must be a JSON object".to_owned()),
    };
    let mut params = CallToolRequestParams::new(call.tool.clone());
    params.arguments = arguments;
    let mut meta = turn_meta(turn_id, lang);
    if call.decision == Some(Decision::Ask) {
        meta.0
            .0
            .insert(MCP_META_ASKED.to_owned(), Value::Bool(true));
    }
    params.meta = Some(meta);
    Ok(params)
}

/// The `tools/call` request for a translated action (ADR-0148), carrying the
/// target server tool's name, its translated arguments, and the turn's id and
/// language.
pub(crate) fn translated_params(
    turn_id: &TurnId,
    lang: Lang,
    tool: &'static str,
    arguments: serde_json::Map<String, Value>,
) -> CallToolRequestParams {
    let mut params = CallToolRequestParams::new(tool);
    params.arguments = Some(arguments);
    params.meta = Some(turn_meta(turn_id, lang));
    params
}

/// Adds what the user said to `params` (ADR-0182): nothing for an empty list.
pub(crate) fn add_said(params: &mut CallToolRequestParams, said: &[SaidTurn]) {
    if said.is_empty() {
        return;
    }
    // Strings, booleans and lists of them: the conversion does not fail, and
    // were it to, the reminders would refuse the words sent without it.
    if let (Some(meta), Ok(said)) = (&mut params.meta, serde_json::to_value(said)) {
        meta.0.0.insert(MCP_META_SAID.to_owned(), said);
    }
}

/// Adds the short tokens of the plugin's linked accounts to `params` in
/// `_meta["jarvis/accounts"]`, keeping the turn's id, language and words.
pub(crate) fn add_accounts(params: &mut CallToolRequestParams, tokens: &[AccountToken]) {
    if tokens.is_empty() {
        return;
    }
    let mut accounts = serde_json::Map::with_capacity(tokens.len());
    for token in tokens {
        accounts.insert(
            token.account_id.as_str().to_owned(),
            Value::String(token.token.clone()),
        );
    }
    let meta = params
        .meta
        .get_or_insert_with(|| RequestMetaObject(MetaObject(serde_json::Map::new())));
    meta.0
        .0
        .insert(MCP_META_ACCOUNTS.to_owned(), Value::Object(accounts));
}

fn turn_meta(turn_id: &TurnId, lang: Lang) -> RequestMetaObject {
    let mut meta = serde_json::Map::with_capacity(2);
    meta.insert(
        MCP_META_TURN_ID.to_owned(),
        Value::String(turn_id.as_str().to_owned()),
    );
    meta.insert(
        MCP_META_LANG.to_owned(),
        Value::String(lang.code().to_owned()),
    );
    RequestMetaObject(MetaObject(meta))
}

/// [`tool_result`], with what the server says of a failure it ran nothing of
/// (ADR-0182): a success never reads so.
pub(crate) fn said_result(call_id: &ToolCallId, result: CallToolResult) -> SaidResult {
    let unrun = result.is_error == Some(true)
        && result
            .meta
            .as_ref()
            .and_then(|meta| meta.0.get(MCP_META_UNRUN))
            == Some(&Value::Bool(true));
    SaidResult {
        unrun,
        result: tool_result(call_id, result),
    }
}

/// The result the model reads. Content the protocol has no place for
/// (audio, embedded resources) is named, not dropped silently. Structured content
/// alone is given as its JSON: MCP asks a server to repeat it as text, and
/// one that did not would otherwise answer nothing.
pub(crate) fn tool_result(call_id: &ToolCallId, result: CallToolResult) -> ToolResult {
    let mut content: Vec<ToolContent> = result
        .content
        .into_iter()
        .map(|block| match block {
            ContentBlock::Text(text) => ToolContent::Text { text: text.text },
            ContentBlock::Image(image) => ToolContent::Image {
                mime_type: image.mime_type,
                data: image.data,
            },
            ContentBlock::Audio(_) => unsupported("audio"),
            ContentBlock::Resource(_) => unsupported("an embedded resource"),
            // Kept for the HUD's sources; the size, icons and
            // metadata are not.
            ContentBlock::ResourceLink(link) => ToolContent::ResourceLink {
                uri: link.uri,
                name: link.name,
                title: link.title,
                description: link.description,
                mime_type: link.mime_type,
            },
            // A kind a later MCP revision adds (`ContentBlock` is non-exhaustive).
            _ => unsupported("content of an unknown kind"),
        })
        .collect();
    if content.is_empty()
        && let Some(structured) = result.structured_content
    {
        content.push(ToolContent::Text {
            text: structured.to_string(),
        });
    }
    // A plugin never says « refused »: that is the core's word.
    let outcome = if result.is_error.unwrap_or(false) {
        ToolOutcome::Failed
    } else {
        ToolOutcome::Done
    };
    // A failed call waits for nothing, answers nothing and names nothing.
    let mut meta = result.meta.filter(|_| outcome == ToolOutcome::Done);
    let awaits = meta.as_mut().and_then(awaited);
    let answer = meta.as_mut().and_then(answer);
    let names = meta.as_mut().and_then(names);
    ToolResult {
        call_id: call_id.clone(),
        content,
        outcome,
        undo: None,
        receipt: None,
        awaits,
        answer,
        names,
    }
}

/// What the result's `_meta` says the plugin waits for, within its bounds;
/// `None` for none, or one the protocol cannot read.
fn awaited(meta: &mut MetaObject) -> Option<Awaits> {
    let value = meta.0.remove(MCP_META_AWAITS)?;
    let awaits = serde_json::from_value::<Awaits>(value)
        .ok()
        .and_then(Awaits::bounded);
    if awaits.is_none() {
        // Never the value: a plugin's words may hold the user's content.
        tracing::warn!("a result's jarvis/awaits is not one Jarvis takes");
    }
    awaits
}

/// The answer to the user the result's `_meta` holds, `None` for none or one
/// the protocol cannot read: the model then answers.
fn answer(meta: &mut MetaObject) -> Option<Localized> {
    let value = meta.0.remove(MCP_META_ANSWER)?;
    let answer = serde_json::from_value(value).ok();
    if answer.is_none() {
        // Never the value: it holds the user's content.
        tracing::warn!("a result's jarvis/answer is not one Jarvis takes");
    }
    answer
}

/// The names of the objects the result lists, from its `_meta`, cleaned and
/// without those that are invisible.
fn names(meta: &mut MetaObject) -> Option<BTreeMap<String, String>> {
    let value = meta.0.remove(MCP_META_NAMES)?;
    let Ok(raw) = serde_json::from_value::<BTreeMap<String, String>>(value) else {
        // Never the value: a plugin's names may hold the user's content.
        tracing::warn!("a result's jarvis/names is not one Jarvis takes");
        return None;
    };
    let names: BTreeMap<String, String> = raw
        .into_iter()
        .filter_map(|(id, name)| jarvis_protocol::connection::cleaned(&name).map(|name| (id, name)))
        .collect();
    (!names.is_empty()).then_some(names)
}

/// An error result with `text`, for the model.
pub(crate) fn error_result(call_id: &ToolCallId, text: impl Into<String>) -> ToolResult {
    ToolResult {
        call_id: call_id.clone(),
        content: vec![ToolContent::Text { text: text.into() }],
        outcome: ToolOutcome::Failed,
        undo: None,
        receipt: None,
        awaits: None,
        answer: None,
        names: None,
    }
}

fn unsupported(kind: &str) -> ToolContent {
    ToolContent::Text {
        text: format!("[the tool returned {kind}, which Jarvis does not read]"),
    }
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{AccountId, AccountToken, MCP_META_ACCOUNTS, PluginId};
    use serde_json::json;

    use super::{
        BTreeMap, CallToolResult, Lang, MCP_META_LANG, MCP_META_SAID, MCP_META_TURN_ID,
        MCP_META_UNRUN, SaidTurn, Tool, ToolCall, ToolCallId, ToolContent, ToolOutcome, TurnId,
        Value, add_accounts, add_said, call_params, said_result, tool_result, tool_spec,
        translated_params,
    };

    fn call(arguments: Value) -> ToolCall {
        ToolCall {
            id: ToolCallId::new("c1"),
            plugin_id: PluginId::new("jarvis.echo"),
            tool: "echo.say".to_owned(),
            arguments,
            decision: None,
            summary: None,
            label: None,
        }
    }

    #[test]
    fn a_call_carries_its_arguments_the_turn_id_and_the_language() {
        let params = call_params(
            &TurnId::new("t-7"),
            Lang::En,
            &call(json!({ "text": "hello" })),
        )
        .unwrap();
        let wire = serde_json::to_value(&params).unwrap();
        assert_eq!(wire["name"], "echo.say");
        assert_eq!(wire["arguments"], json!({ "text": "hello" }));
        assert_eq!(wire["_meta"][MCP_META_TURN_ID], "t-7");
        assert_eq!(wire["_meta"][MCP_META_LANG], "en");

        let mut with_said = call_params(&TurnId::new("t-9"), Lang::Fr, &call(json!({}))).unwrap();
        add_said(&mut with_said, &[]);
        let wire = serde_json::to_value(&with_said).unwrap();
        assert!(wire["_meta"].get(MCP_META_SAID).is_none(), "{wire}");
        let said = SaidTurn {
            said: "dix minutes".to_owned(),
            ..SaidTurn::default()
        };
        add_said(&mut with_said, &[said]);
        let wire = serde_json::to_value(&with_said).unwrap();
        assert_eq!(wire["_meta"][MCP_META_SAID][0]["said"], "dix minutes");
        let translated = translated_params(
            &TurnId::new("t-8"),
            Lang::Fr,
            "update_doc",
            serde_json::Map::new(),
        );
        let wire = serde_json::to_value(&translated).unwrap();
        assert_eq!(wire["_meta"][MCP_META_TURN_ID], "t-8");
        assert_eq!(wire["_meta"][MCP_META_LANG], "fr");
    }

    #[test]
    fn account_tokens_join_meta_without_losing_the_turn_language_or_words() {
        let mut params = call_params(
            &TurnId::new("t-10"),
            Lang::Fr,
            &call(json!({ "text": "hi" })),
        )
        .unwrap();
        let said = SaidTurn {
            said: "oui".to_owned(),
            ..SaidTurn::default()
        };
        add_said(&mut params, &[said]);
        add_accounts(
            &mut params,
            &[AccountToken {
                account_id: AccountId::new("calendar"),
                token: "short-secret".to_owned(),
            }],
        );
        let wire = serde_json::to_value(&params).unwrap();
        assert_eq!(wire["_meta"][MCP_META_ACCOUNTS]["calendar"], "short-secret");
        assert_eq!(wire["_meta"][MCP_META_TURN_ID], "t-10");
        assert_eq!(wire["_meta"][MCP_META_LANG], "fr");
        assert_eq!(wire["_meta"][MCP_META_SAID][0]["said"], "oui");
        assert!(wire["arguments"].get("accounts").is_none());
    }

    #[test]
    fn arguments_that_are_not_an_object_are_refused() {
        assert_eq!(
            call_params(&TurnId::new("t"), Lang::Fr, &call(json!(["a"]))).unwrap_err(),
            "the arguments must be a JSON object"
        );
        let none = call_params(&TurnId::new("t"), Lang::Fr, &call(Value::Null)).unwrap();
        assert!(none.arguments.is_none());
    }

    #[test]
    fn a_failure_that_ran_nothing_says_so_and_a_success_never_does() {
        let said = |is_error: bool| {
            let result: CallToolResult = serde_json::from_value(json!({
                "content": [],
                "isError": is_error,
                "_meta": { MCP_META_UNRUN: true }
            }))
            .unwrap();
            let said = said_result(&ToolCallId::new("c1"), result);
            (said.result.outcome, said.unrun)
        };
        assert_eq!(said(true), (ToolOutcome::Failed, true));
        assert_eq!(said(false), (ToolOutcome::Done, false));
    }

    #[test]
    fn a_result_keeps_text_images_and_the_error_flag() {
        let result: CallToolResult = serde_json::from_value(json!({
            "content": [
                { "type": "text", "text": "fait" },
                { "type": "image", "mimeType": "image/png", "data": "AAAA" },
                { "type": "audio", "mimeType": "audio/wav", "data": "AAAA" }
            ],
            "isError": true
        }))
        .unwrap();
        let converted = tool_result(&ToolCallId::new("c1"), result);
        assert_eq!(converted.outcome, ToolOutcome::Failed);
        assert_eq!(converted.content.len(), 3);
        assert_eq!(
            converted.content[0],
            ToolContent::Text {
                text: "fait".to_owned()
            }
        );
        assert_eq!(
            converted.content[1],
            ToolContent::Image {
                mime_type: "image/png".to_owned(),
                data: "AAAA".to_owned()
            }
        );
        assert!(
            matches!(&converted.content[2], ToolContent::Text { text } if text.contains("audio"))
        );
    }

    #[test]
    fn the_answer_written_for_the_user_is_read_from_a_successful_result() {
        let read = |answer: Value, is_error: bool| {
            let result: CallToolResult = serde_json::from_value(json!({
                "content": [{ "type": "text", "text": "ok" }],
                "isError": is_error,
                "_meta": { "jarvis/answer": answer },
            }))
            .unwrap();
            tool_result(&ToolCallId::new("c1"), result).answer
        };
        let written = json!({ "en": "Today.", "fr": "Aujourd'hui." });
        let answer = read(written.clone(), false).expect("written");
        assert_eq!(answer.get(Lang::En), "Today.");
        assert_eq!(answer.get(Lang::Fr), "Aujourd'hui.");
        assert_eq!(read(written, true), None);
        let english_only = read(json!({ "en": "Today." }), false).expect("English only");
        assert_eq!(english_only.get(Lang::Fr), "Today.");
        for bad in [
            json!("Today."),
            json!({ "fr": "Aujourd'hui" }),
            json!({ "en": "a", "fr": "b", "de": "c" }),
        ] {
            assert_eq!(read(bad, false), None);
        }
    }

    #[test]
    fn the_awaited_answer_of_a_successful_result_is_read_within_its_bounds() {
        let read = |meta: Value, is_error: bool| {
            let result: CallToolResult = serde_json::from_value(json!({
                "content": [{ "type": "text", "text": "ok" }],
                "isError": is_error,
                "_meta": meta,
            }))
            .unwrap();
            tool_result(&ToolCallId::new("c1"), result).awaits
        };
        let declared = json!({ "jarvis/awaits": {
            "tool": "study.quiz_answer",
            "arguments": { "quizId": "q1" },
            "question": "Qui a écrit ?",
        }});
        let awaits = read(declared.clone(), false).expect("declared");
        assert_eq!(awaits.tool, "study.quiz_answer");
        assert_eq!(awaits.arguments, json!({ "quizId": "q1" }));
        assert_eq!(awaits.question.as_deref(), Some("Qui a écrit ?"));
        assert_eq!(read(declared, true), None);
        for bad in [
            json!({}),
            json!({ "jarvis/awaits": "study.quiz_answer" }),
            json!({ "jarvis/awaits": { "tool": "t", "arguments": {}, "plugin": "other" } }),
            json!({ "jarvis/awaits": { "tool": "t", "arguments": { "a": "x".repeat(1_000) } } }),
        ] {
            assert_eq!(read(bad.clone(), false), None, "{bad}");
        }
    }

    #[test]
    fn the_names_in_a_successful_result_are_read_cleaned_and_invisible_ones_ignored() {
        let read = |names: Value, is_error: bool| {
            let result: CallToolResult = serde_json::from_value(json!({
                "content": [{ "type": "text", "text": "ok" }],
                "isError": is_error,
                "_meta": { "jarvis/names": names },
            }))
            .unwrap();
            tool_result(&ToolCallId::new("c1"), result).names
        };
        let names = read(
            json!({
                "r1": "Frais\u{202e}2026",
                "r2": "\u{200b}",
                "r3": "  Rendez-vous  ",
            }),
            false,
        );
        assert_eq!(
            names,
            Some(BTreeMap::from([
                ("r1".to_owned(), "Frais 2026".to_owned()),
                ("r3".to_owned(), "Rendez-vous".to_owned()),
            ]))
        );
        assert!(read(json!({ "r2": "\u{200b}" }), false).is_none());
        assert!(read(json!({ "r1": "Rendez-vous" }), true).is_none());
        for bad in [
            json!(["r1", "Rendez-vous"]),
            json!("Rendez-vous"),
            json!({ "r1": 42 }),
        ] {
            assert!(read(bad, false).is_none());
        }
    }

    #[test]
    fn a_resource_link_is_kept() {
        let result: CallToolResult = serde_json::from_value(json!({
            "content": [{
                "type": "resource_link",
                "uri": "https://jestjs.io/docs",
                "name": "docs",
                "title": "Délais",
                "size": 12,
            }]
        }))
        .unwrap();
        assert_eq!(
            tool_result(&ToolCallId::new("c1"), result).content,
            [ToolContent::ResourceLink {
                uri: "https://jestjs.io/docs".to_owned(),
                name: "docs".to_owned(),
                title: Some("Délais".to_owned()),
                description: None,
                mime_type: None,
            }]
        );
    }

    #[test]
    fn structured_content_alone_is_given_as_json() {
        let result: CallToolResult = serde_json::from_value(json!({
            "content": [],
            "structuredContent": { "temp": 12 }
        }))
        .unwrap();
        let converted = tool_result(&ToolCallId::new("c1"), result);
        assert_eq!(
            converted.content,
            [ToolContent::Text {
                text: r#"{"temp":12}"#.to_owned()
            }]
        );
        // Repeated as text by the server: given once.
        let result: CallToolResult = serde_json::from_value(json!({
            "content": [{ "type": "text", "text": "12 degrees" }],
            "structuredContent": { "temp": 12 }
        }))
        .unwrap();
        assert_eq!(tool_result(&ToolCallId::new("c1"), result).content.len(), 1);
    }

    #[test]
    fn a_tool_without_description_gets_an_empty_one() {
        let tool: Tool = serde_json::from_value(json!({
            "name": "echo.say",
            "inputSchema": { "type": "object" }
        }))
        .unwrap();
        let spec = tool_spec(tool);
        assert_eq!(spec.name, "echo.say");
        assert_eq!(spec.description, "");
        assert_eq!(spec.input_schema, json!({ "type": "object" }));
    }
}
