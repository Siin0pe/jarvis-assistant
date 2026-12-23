//! The card a launch computes on (ADR-0125): asked of llama-server before
//! the first launch, whoever asks first, and passed as `--device`.

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fake_server.rs"]
mod fake_server;
#[path = "support/setup.rs"]
mod setup;

use fake_server::FAKE_PROCESS;
use jarvis_model::{DeviceId, DeviceListing, Placement};
use jarvis_protocol::{GpuBackend, GraphicsChoice, LaunchSettings, Mib, ModelServer as _};
use setup::{Setup, setup, timings};

const RADEON: DeviceId = DeviceId {
    backend: GpuBackend::Vulkan,
    index: 1,
};

/// A machine with an RX 6800 XT, second after the processor's own chip.
fn on_radeon(choice: GraphicsChoice) -> Setup {
    let s = setup(timings());
    s.fake.state().devices = Some(DeviceListing {
        stdout: "Available devices:\n  \
                 Vulkan0: AMD Radeon(TM) Graphics (32199 MiB, 31000 MiB free)\n  \
                 Vulkan1: AMD Radeon RX 6800 XT (16368 MiB, 15000 MiB free)\n"
            .to_owned(),
        stderr: "D ggml_vulkan: 0 = AMD Radeon(TM) Graphics (AMD) | uma: 1 | rebar: 1\n\
                 D ggml_vulkan: 1 = AMD Radeon RX 6800 XT (AMD) | uma: 0 | rebar: 1\n"
            .to_owned(),
    });
    choose(&s, choice);
    s
}

fn choose(s: &Setup, graphics: GraphicsChoice) {
    s.manager.launch_with(LaunchSettings {
        graphics,
        ..LaunchSettings::default()
    });
}

/// The `--device` of the last launch.
fn device(s: &Setup) -> Option<String> {
    let state = s.fake.state();
    let args = &state.launches.last().unwrap().args;
    let flag = args.iter().position(|arg| arg == "--device")?;
    Some(args[flag + 1].to_string_lossy().into_owned())
}

#[tokio::test]
async fn a_start_alone_finds_the_card_and_computes_on_it() {
    // Nothing read the machine before: the command line, a test, a refactor.
    let s = on_radeon(GraphicsChoice::Automatic);
    s.manager.start(&s.profile).await.unwrap();
    assert_eq!(device(&s).as_deref(), Some("Vulkan1"));
}

#[tokio::test]
async fn another_choice_is_read_by_the_next_launch_without_a_new_listing() {
    let s = on_radeon(GraphicsChoice::Automatic);
    assert_eq!(s.manager.best_device().await.unwrap().id, RADEON);
    s.manager.start(&s.profile).await.unwrap();
    choose(&s, GraphicsChoice::Processor);
    s.manager.start(&s.profile).await.unwrap();
    assert_eq!(device(&s).as_deref(), Some("none"));
    assert_eq!(s.fake.state().listings, 1);
}

#[tokio::test]
async fn a_program_that_lists_nothing_keeps_its_own_choice_and_still_starts() {
    let s = setup(timings());
    assert_eq!(s.manager.best_device().await, None);
    s.manager.start(&s.profile).await.unwrap();
    assert_eq!(device(&s), None);
    // Asked again: a failure is not kept.
    assert_eq!(s.fake.state().listings, 2);
}

#[tokio::test]
async fn a_listing_that_never_ends_does_not_hold_the_start() {
    let s = on_radeon(GraphicsChoice::Automatic);
    s.fake.state().listing_hangs = true;
    s.manager.start(&s.profile).await.unwrap();
    assert_eq!(device(&s), None);
}

#[tokio::test]
async fn the_running_server_says_its_process_its_card_and_the_cards_memory() {
    let s = on_radeon(GraphicsChoice::Automatic);
    assert_eq!(s.manager.running(), None);
    s.manager.start(&s.profile).await.unwrap();
    let running = s.manager.running().unwrap();
    assert_eq!(running.process_id, Some(FAKE_PROCESS));
    assert_eq!(running.placement, Some(Placement::Card(RADEON)));
    assert_eq!(running.dedicated, Some(Mib::new(16_368)));
    assert_eq!(running.card.as_deref(), Some("AMD Radeon RX 6800 XT"));
    s.manager.stop().await.unwrap();
    assert_eq!(s.manager.running(), None);
}

#[tokio::test]
async fn a_choice_made_while_the_cards_are_listed_is_this_launchs() {
    let s = on_radeon(GraphicsChoice::Automatic);
    s.fake.state().listing_hangs = true;
    let (started, ()) = tokio::join!(s.manager.start(&s.profile), async {
        // The listing is under way.
        while s.fake.state().listings == 0 {
            tokio::task::yield_now().await;
        }
        choose(&s, GraphicsChoice::Processor);
    });
    started.unwrap();
    assert_eq!(device(&s).as_deref(), Some("none"));
    assert!(!s.manager.launched_with_other_settings());
}

#[tokio::test]
async fn a_choice_made_after_the_launch_read_the_settings_is_told() {
    let s = on_radeon(GraphicsChoice::Automatic);
    assert!(
        !s.manager.launched_with_other_settings(),
        "nothing launched"
    );
    s.manager.start(&s.profile).await.unwrap();
    assert!(!s.manager.launched_with_other_settings());
    choose(&s, GraphicsChoice::Processor);
    assert!(s.manager.launched_with_other_settings());
    s.manager.start(&s.profile).await.unwrap();
    assert!(!s.manager.launched_with_other_settings());
}

#[tokio::test]
async fn a_launch_whose_cards_memory_is_unknown_is_left_to_llama_server() {
    let s = on_radeon(GraphicsChoice::Automatic);
    if let Some(listing) = &mut s.fake.state().devices {
        listing.stderr.clear();
    }
    s.manager.start(&s.profile).await.unwrap();
    assert_eq!(device(&s), None);
}
