//! Wire contract of the answers to paging and to the model picker
//! (CDC §6.7): the HUD reads the cursors and profiles as written here.

use jarvis_protocol::{
    CommandOutcome, HistoryCursor, ModelProfile, ModelProfileId, ProfileOrigin, SessionId,
    SessionSummary,
};
use serde_json::json;

#[test]
fn the_paged_and_profile_answers_keep_the_huds_shape() {
    let sessions = CommandOutcome::Sessions {
        sessions: vec![SessionSummary {
            id: SessionId::new("s1"),
            preview: "ouvre Word".into(),
            turn_count: 2,
            created_at_ms: jarvis_protocol::Timestamp::new(10),
            updated_at_ms: jarvis_protocol::Timestamp::new(20),
        }],
        next: Some(HistoryCursor {
            updated_at_ms: jarvis_protocol::Timestamp::new(20),
            session_id: SessionId::new("s1"),
        }),
    };
    assert_eq!(
        serde_json::to_value(&sessions).unwrap(),
        json!({
            "status": "sessions",
            "sessions": [{
                "id": "s1",
                "preview": "ouvre Word",
                "turnCount": 2,
                "createdAtMs": 10,
                "updatedAtMs": 20,
            }],
            "next": { "updatedAtMs": 20, "sessionId": "s1" },
        })
    );

    let profiles = CommandOutcome::Profiles {
        profiles: vec![ModelProfile {
            name: ModelProfileId::new("standard"),
            origin: ProfileOrigin::Manual,
            base_url: jarvis_protocol::LOCAL_MODEL_SERVER.into(),
            model: "model.gguf".into(),
            mmproj: None,
            ctx_size: jarvis_protocol::CATALOGUE_CONTEXT,
            local: true,
        }],
        active: ModelProfileId::new("standard"),
    };
    let value = serde_json::to_value(&profiles).unwrap();
    assert_eq!(value["status"], json!("profiles"));
    assert_eq!(value["active"], json!("standard"));
    assert_eq!(value["profiles"][0]["name"], json!("standard"));
    assert_eq!(value["profiles"][0]["ctxSize"], json!(32_768));

    let added = CommandOutcome::ProfileAdded {
        profiles: vec![ModelProfile::custom("/home/me/gros.gguf")],
        active: ModelProfileId::new("standard"),
        exceeds_card: true,
    };
    let value = serde_json::to_value(&added).unwrap();
    assert_eq!(value["status"], json!("profile_added"));
    assert_eq!(value["active"], json!("standard"));
    assert_eq!(value["exceedsCard"], json!(true));
    assert_eq!(
        value["profiles"][0]["name"],
        json!(jarvis_protocol::CUSTOM_PROFILE)
    );
}
