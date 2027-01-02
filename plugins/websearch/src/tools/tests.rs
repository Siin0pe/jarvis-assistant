//! Unit tests for the MCP tools, their descriptions, schemas and browser
//! links.

#[cfg(test)]
#[path = "../../../../crates/jarvis-protocol/tests/support/descriptions.rs"]
mod descriptions;

use jarvis_protocol::Lang;
use rmcp::model::ContentBlock;
use serde_json::json;

use super::{QUERY_API, WebSearchTool, api_text, browser_link, search_text, tools};
use crate::ApiAnswer;
use crate::report::SearchHit;

#[test]
fn the_tools_served_are_every_name_in_order() {
    let served: Vec<String> = tools().into_iter().map(|tool| tool.name.into()).collect();
    let named: Vec<&str> = WebSearchTool::ALL.iter().map(WebSearchTool::name).collect();
    assert_eq!(served, named);
    let tools = tools();
    assert_eq!(
        tools[0].input_schema["required"],
        json!(["query", "language"])
    );
    assert_eq!(
        tools[0].input_schema["properties"]["language"]["enum"],
        json!(["fr", "en"])
    );
}

#[test]
fn an_answer_holds_only_the_figures_under_the_date() {
    let mut answer = ApiAnswer {
        url: "https://api.example.com/".into(),
        site: "api.example.com".into(),
        text: r#"{"chance":12}"#.into(),
        missing: Vec::new(),
        truncated: false,
    };
    let now = "2026-12-22T22:05[Europe/Paris]".parse().unwrap();
    assert_eq!(
        api_text(&answer, &now),
        "Today is Tuesday 2026-12-22, 22:05. From api.example.com:\n{\"chance\":12}"
    );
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

#[test]
fn no_description_quotes_a_user_or_orders_another_tool() {
    for tool in tools() {
        descriptions::assert_described(&json!(tool));
    }
}

/// With nothing said of it, the model names a quote's title and author from
/// memory instead of searching, and rewords the quote.
#[test]
fn the_search_says_it_finds_where_a_quote_comes_from() {
    let search = json!(tools()[0]);
    let described = search["description"].as_str().unwrap();
    for fact in [
        "where a quote, song lyrics or a line from a film or a book comes from",
        "recalled from memory is often wrong",
        "what no result shows stays unverified",
        "Searches worded almost alike return the same pages",
    ] {
        assert!(described.contains(fact), "{fact}");
    }
    let query = &search["inputSchema"]["properties"]["query"]["description"];
    assert!(query.as_str().unwrap().contains("word for word"));
}

/// With nothing said of it, the model calls a figure cold or high with
/// nothing to compare it with.
#[test]
fn the_figures_come_with_what_a_judgement_of_them_takes() {
    for fact in [
        "current=temperature_2m,apparent_temperature,weather_code",
        "pm2_5 (european_aqi: 0-20 good, 20-40 fair, 40-60 moderate, 60-80 poor, \
        80-100 very poor, above 100 extremely poor)",
        "not what is usual for a place or a season",
        "only against a reference that can be named",
    ] {
        assert!(QUERY_API.contains(fact), "{fact}");
    }
}

#[test]
fn a_search_result_holds_only_the_results() {
    let hit = SearchHit {
        title: "20 Minutes".into(),
        url: "https://www.20minutes.fr/".into(),
        snippet: "L'actualité du jour".into(),
    };
    assert_eq!(
        search_text("actus", &[hit]),
        "Search results from DuckDuckGo for \"actus\":\n\n1. 20 Minutes\n   https://www.20minutes.fr/\n   L'actualité du jour"
    );
    assert_eq!(
        search_text("actus", &[]),
        "No results from DuckDuckGo for \"actus\"."
    );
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
