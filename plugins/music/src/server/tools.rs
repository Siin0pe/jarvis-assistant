//! The tools as the model reads them.

use jarvis_protocol_derive::WireName;
use rmcp::model::Tool;
use serde::Deserialize;
use serde_json::json;

/// The tools of this plugin. Each name is written once, here: the list
/// served, the dispatch and the tests read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, WireName)]
#[wire_name(get = "name", from = "from_name", all = "ALL")]
pub(super) enum MusicTool {
    #[serde(rename = "music.playing")]
    Playing,
    #[serde(rename = "music.play")]
    Play,
    #[serde(rename = "music.pause")]
    Pause,
    #[serde(rename = "music.next")]
    Next,
    #[serde(rename = "music.previous")]
    Previous,
}

impl MusicTool {
    /// What the tool does, as the model reads it.
    const fn description(self) -> &'static str {
        match self {
            Self::Playing => {
                "Give the song or video playing, its artist and its player. \
                 Example: \"c'est quoi ce titre ?\" → {}."
            }
            Self::Play => {
                "Play again the music or video that is paused. It cannot look for a song, an \
                 artist or a playlist: asked for one, say so and do not call it. \
                 Example: \"remets la musique\" → {}."
            }
            Self::Pause => {
                "Pause the music or video that plays. For Jarvis's own listening, this is not \
                 the tool. \
                 Example: \"mets la musique en pause\" → {}."
            }
            Self::Next => {
                "Skip to the next song. \
                 Example: \"change de musique sur Spotify stp\" → {\"player\":\"Spotify\"}; \
                 \"chanson suivante\" → {}."
            }
            Self::Previous => {
                "Go back to the previous song. \
                 Example: \"remets celle d'avant\" → {}."
            }
        }
    }
}

/// The list served.
pub(super) fn tools() -> Vec<Tool> {
    MusicTool::ALL
        .into_iter()
        .map(|tool| {
            let properties = match tool {
                MusicTool::Playing => json!({}),
                MusicTool::Play | MusicTool::Pause | MusicTool::Next | MusicTool::Previous => {
                    json!({ "player": {
                        "type": "string",
                        "description": "Only when the user names it: Spotify, Chrome…",
                    } })
                }
            };
            Tool::new(
                tool.name(),
                tool.description(),
                rmcp::object!({
                    "type": "object",
                    "properties": properties,
                    "additionalProperties": false
                }),
            )
        })
        .collect()
}
