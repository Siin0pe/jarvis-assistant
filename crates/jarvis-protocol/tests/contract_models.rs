//! Wire contract of the models' installation: what the HUD's
//! first start screen reads in `models.state`, and its two commands.

use jarvis_protocol::{
    Command, Event, InstallPhase, Lang, ModelFailure, ModelInstall, ModelItem, ModelItemStatus,
    ModelPart,
};
use serde_json::json;

#[test]
fn models_state_carries_each_model_and_the_whole() {
    let event = Event::ModelsState {
        install: ModelInstall {
            phase: InstallPhase::Running,
            items: vec![
                ModelItem {
                    model_id: "pocket-tts-fr-estelle".into(),
                    part: ModelPart::Voice,
                    lang: Some(Lang::Fr),
                    status: ModelItemStatus::Downloading,
                    done_bytes: jarvis_protocol::Bytes::new(1_000),
                    total_bytes: jarvis_protocol::Bytes::new(4_000),
                },
                ModelItem {
                    model_id: "silero-vad-v6".into(),
                    part: ModelPart::Listening,
                    lang: None,
                    status: ModelItemStatus::Failed {
                        failure: ModelFailure::Server,
                    },
                    done_bytes: jarvis_protocol::Bytes::new(0),
                    total_bytes: jarvis_protocol::Bytes::new(2_000),
                },
            ],
            done_bytes: jarvis_protocol::Bytes::new(1_000),
            total_bytes: jarvis_protocol::Bytes::new(6_000),
            remaining_ms: Some(jarvis_protocol::Millis::new(9_000)),
            error: None,
        },
    };

    assert_eq!(
        serde_json::to_value(&event).unwrap(),
        json!({
            "type": "models.state",
            "install": {
                "phase": "running",
                "items": [
                    {
                        "modelId": "pocket-tts-fr-estelle",
                        "part": "voice",
                        "lang": "fr",
                        "status": { "state": "downloading" },
                        "doneBytes": 1000,
                        "totalBytes": 4000
                    },
                    {
                        "modelId": "silero-vad-v6",
                        "part": "listening",
                        "lang": null,
                        "status": { "state": "failed", "failure": "server" },
                        "doneBytes": 0,
                        "totalBytes": 2000
                    }
                ],
                "doneBytes": 1000,
                "totalBytes": 6000,
                "remainingMs": 9000,
                "error": null
            }
        })
    );
}

#[test]
fn the_commands_carry_nothing_the_user_cannot_say() {
    assert_eq!(
        serde_json::from_value::<Command>(json!({ "type": "models.download" })).unwrap(),
        Command::ModelsDownload
    );
    assert_eq!(
        serde_json::from_value::<Command>(json!({ "type": "models.pause" })).unwrap(),
        Command::ModelsPause
    );
}
