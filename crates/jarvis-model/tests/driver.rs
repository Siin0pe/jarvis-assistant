//! A llama-server that cannot use the NVIDIA card it ships for says so in the
//! `down` reason shown in the HUD, never in silence (ADR-0070). The
//! fake process exits the way the real one does on a machine with no NVIDIA
//! driver.

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fake_server.rs"]
mod fake_server;
#[path = "support/logs.rs"]
mod logs;
#[path = "support/setup.rs"]
mod setup;

use jarvis_protocol::{ModelHealth, ModelServer};
use setup::{setup, timings};

/// Starts a server whose process exits at once with `status` and `line`, and
/// returns the reason of the `down` state it ends in.
async fn down_reason(status: &str, line: Option<&str>) -> String {
    let s = setup(timings());
    {
        let mut state = s.fake.state();
        state.exit_after = Some(0);
        state.exit = (status.to_owned(), line.map(str::to_owned));
    }
    s.manager.start(&s.profile).await.unwrap_err();
    match s.manager.health().await {
        ModelHealth::Down { reason } => reason,
        other => panic!("not down: {other:?}"),
    }
}

#[tokio::test]
async fn selected_device_reaches_the_server_on_each_start() {
    for device in ["CUDA0", "Vulkan1", "none"] {
        let s = setup(timings());
        s.device.set(device.to_owned()).unwrap();
        for _ in 0..2 {
            s.manager.start(&s.profile).await.unwrap();
            s.manager.stop().await.unwrap();
        }
        let state = s.fake.state();
        assert_eq!(state.launches.len(), 2);
        for spec in &state.launches {
            assert!(
                spec.args
                    .windows(2)
                    .any(|pair| pair[0] == "--device" && pair[1] == device)
            );
        }
    }
}

#[tokio::test]
async fn a_missing_cuda_library_or_driver_is_said_in_words() {
    for (status, line) in [
        ("exit code: 0xc0000135", None),
        (
            "exit code: 3",
            Some("CUDA error: CUDA driver version is insufficient for CUDA runtime version"),
        ),
    ] {
        let reason = down_reason(status, line).await;
        assert!(reason.contains("NVIDIA graphics driver"), "{reason}");
        assert!(reason.contains("580"), "{reason}");
        // The status stays after the sentence, for whoever reads the logs.
        assert!(reason.contains(status), "{reason}");
    }
}

#[tokio::test]
async fn another_failure_gets_no_driver_advice() {
    let reason = down_reason("exit code: 1", Some("error: model file is corrupt")).await;
    assert!(!reason.contains("NVIDIA"), "{reason}");
    assert!(reason.contains("model file is corrupt"), "{reason}");
}

/// The hint is not an excuse to log the error line (ADR-0013).
#[tokio::test]
async fn the_driver_hint_does_not_put_the_error_line_in_a_log() {
    let (logs, _guard) = logs::Captured::start();
    let line = "CUDA driver version is insufficient stderr-marker-9c1d";
    down_reason("exit code: 3", Some(line)).await;
    assert!(
        !logs.text().contains("stderr-marker-9c1d"),
        "{}",
        logs.text()
    );
}
