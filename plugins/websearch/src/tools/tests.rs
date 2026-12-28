//! Unit tests for the MCP tools, their descriptions, browser links and
//! language metadata parsing.

use jarvis_protocol::Lang;
use rmcp::model::ContentBlock;
use serde_json::json;

use super::{
    QUERY_API, READ_FIGURES, READ_NEXT, WebSearchTool, api_text, browser_link, lang_from_meta,
    search_text, tools,
};
use crate::ApiAnswer;
use crate::report::{SearchEngine, SearchHit, SearchReport};

#[test]
fn the_tools_served_are_every_name_in_order() {
    let served: Vec<String> = tools().into_iter().map(|tool| tool.name.into()).collect();
    let named: Vec<&str> = WebSearchTool::ALL.iter().map(WebSearchTool::name).collect();
    assert_eq!(served, named);
}

/// A search whose snippets hold no answer is followed by a page read:
/// the model calls `websearch.read` only when the descriptions say so
/// (JAR-469, measured in `docs/research/core-and-model.md`).
#[test]
fn the_descriptions_send_the_model_to_read_the_page() {
    let described: Vec<String> = tools()
        .into_iter()
        .map(|tool| tool.description.unwrap_or_default().into_owned())
        .collect();
    let [search, read, _] = described.as_slice() else {
        panic!("search, read, then query_api");
    };
    assert!(search.contains("call websearch.read on the most relevant result"));
    assert!(search.contains("never send the user to a site you can read"));
    assert!(read.contains("after websearch.search when the snippets do not answer"));
}

#[test]
fn an_answer_comes_under_the_date_and_ends_with_how_to_read_it() {
    let mut answer = ApiAnswer {
        url: "https://api.example.com/".into(),
        site: "api.example.com".into(),
        text: r#"{"chance":12}"#.into(),
        missing: Vec::new(),
        truncated: false,
    };
    let now = "2026-12-22T22:05[Europe/Paris]".parse().unwrap();
    let text = api_text(&answer, &now);
    assert!(
        text.starts_with(
            "Today is Tuesday 2026-12-22, 22:05. From api.example.com:\n{\"chance\":12}"
        )
    );
    assert!(text.ends_with(READ_FIGURES));
    assert!(!text.contains("was cut"));
    assert!(!text.contains("No field"));
    answer.missing = vec!["/rain".into(), "/wind".into()];
    assert!(api_text(&answer, &now).contains("[No field at /rain, /wind:"));
    answer.truncated = true;
    assert!(api_text(&answer, &now).contains("was cut"));
}

/// A quote or a space the model has to encode is left out with the filter
/// around it: the fuel prices were then those of other towns.
#[test]
fn the_addresses_given_need_no_encoding() {
    let addresses: Vec<&str> = QUERY_API
        .split_whitespace()
        .filter(|word| word.starts_with("https://"))
        .collect();
    assert_eq!(addresses.len(), 10);
    for address in addresses {
        assert_eq!(url::Url::parse(address).unwrap().as_str(), address);
    }
}

/// « Qui a gagné la Coupe du monde 2026 ? » was answered from memory:
/// « elle n'a pas encore eu lieu » (JAR-498).
#[test]
fn the_description_sends_recent_facts_to_the_web_and_no_others() {
    let tools = tools();
    let search = tools[0].description.as_deref().unwrap_or_default();
    assert!(search.contains("Never say a recent event has not happened yet without searching"));
    assert!(search.contains("Facts that never change"));
}

#[test]
fn results_end_with_what_to_do_next_and_no_result_does_not() {
    let hit = SearchHit {
        title: "20 Minutes".into(),
        url: "https://www.20minutes.fr/".into(),
        snippet: "L'actualité du jour".into(),
    };
    let mut report = SearchReport {
        engine: SearchEngine::DuckDuckGo,
        hits: vec![hit],
        refused: None,
    };
    assert!(search_text("actus", &report).ends_with(READ_NEXT));
    report.hits.clear();
    assert!(!search_text("actus", &report).contains(READ_NEXT));
}

#[test]
fn lang_meta_reads_known_codes_and_defaults_to_french() {
    assert_eq!(lang_from_meta(Some(&json!("en"))), Lang::En);
    assert_eq!(lang_from_meta(Some(&json!("fr"))), Lang::Fr);
    assert_eq!(lang_from_meta(Some(&json!("de"))), Lang::Fr);
    assert_eq!(lang_from_meta(Some(&json!(42))), Lang::Fr);
    assert_eq!(lang_from_meta(None), Lang::Fr);
}

#[test]
fn browser_link_follows_the_language() {
    let ContentBlock::ResourceLink(fr) = browser_link("fromage", Lang::Fr) else {
        panic!("expected a resource link");
    };
    assert_eq!(
        fr.title.as_deref(),
        Some("Rechercher « fromage » sur le web")
    );
    assert_eq!(
        fr.description.as_deref(),
        Some("Ouvrir cette recherche dans le navigateur")
    );

    let ContentBlock::ResourceLink(en) = browser_link("cheese", Lang::En) else {
        panic!("expected a resource link");
    };
    assert_eq!(en.title.as_deref(), Some("Search the web for \"cheese\""));
    assert_eq!(
        en.description.as_deref(),
        Some("Open this search in the browser")
    );
}
