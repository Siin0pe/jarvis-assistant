//! Wire contract of the models' installation: what the HUD's
//! first start screen reads in `models.state`, and its two commands.

use jarvis_protocol::{
    Bytes, Command, CommandOutcome, Event, InstallPhase, Lang, ModelFailure, ModelInstall,
    ModelItem, ModelItemStatus, ModelPart, ModelsFolderCheck, ModelsFolderDestination,
    ModelsFolderFailure, ModelsFolderInfo, ModelsFolderMove, ModelsFolderState,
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

#[test]
fn the_models_folder_commands_and_check_answer_keep_their_shape() {
    assert_eq!(
        serde_json::from_value::<Command>(json!({ "type": "modelsFolder.check", "folder": null }))
            .unwrap(),
        Command::ModelsFolderCheck { folder: None }
    );
    assert_eq!(
        serde_json::from_value::<Command>(json!({ "type": "modelsFolder.move", "folder": "/new" }))
            .unwrap(),
        Command::ModelsFolderMove {
            folder: Some("/new".into())
        }
    );
    assert_eq!(
        serde_json::from_value::<Command>(json!({ "type": "modelsFolder.cancel" })).unwrap(),
        Command::ModelsFolderCancel
    );
    let outcome = CommandOutcome::ModelsFolder {
        check: ModelsFolderCheck {
            state: ModelsFolderState {
                folder: ModelsFolderInfo {
                    folder: "/models/Jarvis/models".into(),
                    size_bytes: Bytes::new(1_000),
                    free_bytes: Some(Bytes::new(5_000)),
                    present: true,
                    is_default: true,
                },
                moving: ModelsFolderMove::Moving {
                    destination: "/new/Jarvis/models".into(),
                    done_bytes: Bytes::new(400),
                    total_bytes: Bytes::new(1_000),
                },
            },
            destination: Some(ModelsFolderDestination {
                folder: "/new/Jarvis/models".into(),
                needed_bytes: Bytes::new(1_000),
                free_bytes: Some(Bytes::new(5_000)),
                failure: Some(ModelsFolderFailure::DiskFull),
            }),
        },
    };
    let value = serde_json::to_value(&outcome).unwrap();
    assert_eq!(value["status"], json!("models_folder"));
    assert_eq!(value["check"]["state"]["folder"]["sizeBytes"], json!(1000));
    assert_eq!(value["check"]["state"]["moving"]["phase"], json!("moving"));
    assert_eq!(value["check"]["destination"]["failure"], json!("disk_full"));
    assert!(
        serde_json::from_value::<Command>(
            json!({ "type": "modelsFolder.move", "folder": "/new", "extra": true })
        )
        .is_err()
    );
}
