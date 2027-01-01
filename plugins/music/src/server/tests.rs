//! The server over a player of the test: its list, its dispatch and its
//! refusals.

#[cfg(test)]
#[path = "../../../../crates/jarvis-protocol/tests/support/descriptions.rs"]
mod descriptions;

use std::time::Duration;

use serde_json::{Value, json};
use tokio::time::{Instant, sleep};

use jarvis_plugins::test_support::{complete, request, text_of};

use super::{Action, CancellationToken, ErrorData, MusicServer, tools};
use crate::player::State;
use crate::players::fake::{Desk, Takes, song};

async fn called(
    desk: &Desk,
    name: &'static str,
    arguments: Value,
) -> Result<(String, bool), ErrorData> {
    let server = MusicServer::new(desk.clone());
    let result = server
        .dispatch(request(name, Some(arguments)), CancellationToken::new())
        .await
        .map(complete)?;
    Ok((
        text_of(&result).to_owned(),
        result.is_error.unwrap_or_default(),
    ))
}

/// Each name reaches its own action: a wrong line of the dispatch would
/// pause instead of skipping.
#[tokio::test(start_paused = true)]
async fn each_tool_does_what_its_name_says() {
    let asked = async |name| {
        let desk = Desk::playing(&[song("One"), song("Two"), song("Three")], 1);
        let paused = name == "music.play";
        if paused {
            desk.set(State::Paused);
        }
        let (text, failed) = called(&desk, name, json!({})).await.expect("a result");
        assert!(!failed, "{name}: {text}");
        text
    };
    assert_eq!(
        asked("music.playing").await,
        "Spotify is playing: \"Two\" by \"Band\"."
    );
    assert_eq!(asked("music.play").await, "Spotify is playing again.");
    assert_eq!(asked("music.pause").await, "Spotify is paused.");
    assert_eq!(
        asked("music.next").await,
        "Done. Spotify is playing: \"Three\" by \"Band\"."
    );
    assert_eq!(
        asked("music.previous").await,
        "Done. Spotify is playing: \"One\" by \"Band\"."
    );
}

#[tokio::test(start_paused = true)]
async fn a_player_that_is_not_open_is_an_error_the_model_reads() {
    let desk = Desk::playing(&[song("One")], 0);
    let (text, failed) = called(&desk, "music.next", json!({ "player": "Deezer" }))
        .await
        .expect("a result");
    assert!(failed);
    assert!(text.contains(r#""players":["Spotify"]"#), "{text}");
    assert_eq!(desk.asked(), []);
}

#[tokio::test(start_paused = true)]
async fn what_the_tools_do_not_take_is_refused_before_any_player_is_asked() {
    let desk = Desk::playing(&[song("One"), song("Two")], 0);
    for (name, arguments) in [
        ("music.play", json!({ "title": "Hello" })),
        ("music.next", json!({ "player": 3 })),
        ("music.playing", json!({ "player": "Spotify" })),
        ("music.stop", json!({})),
    ] {
        assert!(called(&desk, name, arguments).await.is_err(), "{name}");
    }
    assert_eq!(desk.asked(), []);
}

#[tokio::test(start_paused = true)]
async fn a_cancelled_call_asks_no_player() {
    let desk = Desk::playing(&[song("One"), song("Two")], 0);
    let cancel = CancellationToken::new();
    cancel.cancel();
    let refused = MusicServer::new(desk.clone())
        .dispatch(request("music.next", None), cancel)
        .await;
    assert!(refused.is_err());
    assert_eq!(desk.asked(), []);
}

/// « Stop » while a player hangs does not wait for it.
#[tokio::test(start_paused = true)]
async fn a_call_cancelled_while_a_player_hangs_ends_at_once() {
    let desk = Desk::playing(&[song("One"), song("Two")], 0).that(Takes::Hangs);
    let cancel = CancellationToken::new();
    let after = Duration::from_millis(100);
    let start = Instant::now();
    tokio::spawn({
        let cancel = cancel.clone();
        async move {
            sleep(after).await;
            cancel.cancel();
        }
    });
    let ended = MusicServer::new(desk.clone())
        .dispatch(request("music.next", None), cancel)
        .await;
    assert!(ended.is_err());
    assert_eq!(start.elapsed(), after);
    assert_eq!(desk.asked(), [Action::Next]);
}

/// The manifest declares the tools served, in order.
#[test]
fn every_tool_is_declared() {
    let manifest =
        jarvis_protocol::PluginManifest::from_toml(include_str!("../../jarvis-plugin.toml"))
            .expect("a valid manifest");
    let declared: Vec<String> = manifest
        .engine
        .expect("an engine surface")
        .tools
        .into_iter()
        .map(|tool| tool.name)
        .collect();
    let served = tools::tools();
    let names: Vec<&str> = served.iter().map(|tool| tool.name.as_ref()).collect();
    assert_eq!(declared, names);
}

#[test]
fn no_description_quotes_a_user_or_orders_another_tool() {
    for tool in tools::tools() {
        descriptions::assert_described(&serde_json::json!(tool));
    }
}
