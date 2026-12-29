//! Scripted event streams, as the core would publish them, for the HUD and
//! the CLI to work without the core. `cargo test` writes them as JSON
//! fixtures next to the TypeScript bindings.

use crate::event::EventEnvelope;

mod actions;
mod activity;
mod answers;
mod cards;
mod edges;
mod exchanges;
mod idle;
mod microphone;
mod models;
mod navigation;
mod popups;
mod profiles;
mod reduced;
mod script;
mod shortcuts;
mod states;
mod theme;
mod turns;
mod upcoming;
mod updates;
mod voice_settings;
mod weather;

pub use actions::action_cards;
pub use activity::activity_turn;
pub use answers::{
    answer_stream, attached_files, live_transcript, long_answer, long_request, typed_stop,
};
pub use cards::{permission_command, permission_untrusted};
pub use edges::{indicators, model_down, model_starting, web_search};
pub use exchanges::recent_exchanges;
pub use idle::{idle_events, reminder_notice};
pub use microphone::microphone_modes;
pub use models::first_start;
pub use navigation::navigation;
pub use popups::{popup_file_change, popup_office_changes, popup_screen_look, popup_sources};
pub use profiles::profile_switch;
pub use reduced::notice_stack;
pub use shortcuts::shortcuts_unavailable;
pub use states::{
    core_states, listening, orb_cycle, paused, rest, speaking, telemetry, thinking, tool_turn,
};
pub use theme::theme_switch;
pub use turns::{failed_turn, full_turn, interrupted_turn, permission_ask};
pub use upcoming::upcoming_reminder;
pub use updates::updates;
pub use voice_settings::voice_settings;
pub use weather::weather_reading;

/// Every scenario, by fixture name.
#[must_use]
pub fn all() -> Vec<(&'static str, Vec<EventEnvelope>)> {
    vec![
        ("rest", rest()),
        ("paused", paused()),
        ("listening", listening()),
        ("thinking", thinking()),
        ("speaking", speaking()),
        ("tool_turn", tool_turn()),
        ("telemetry", telemetry()),
        ("full_turn", full_turn()),
        ("permission_ask", permission_ask()),
        ("permission_command", permission_command()),
        ("permission_untrusted", permission_untrusted()),
        ("interrupted_turn", interrupted_turn()),
        ("reminder_notice", reminder_notice()),
        ("failed_turn", failed_turn()),
        ("idle_events", idle_events()),
        ("navigation", navigation()),
        ("core_states", core_states()),
        ("orb_cycle", orb_cycle()),
        ("answer_stream", answer_stream()),
        ("live_transcript", live_transcript()),
        ("long_answer", long_answer()),
        ("long_request", long_request()),
        ("typed_stop", typed_stop()),
        ("attached_files", attached_files()),
        ("model_starting", model_starting()),
        ("model_down", model_down()),
        ("web_search", web_search()),
        ("indicators", indicators()),
        ("notice_stack", notice_stack()),
        ("profile_switch", profile_switch()),
        ("microphone_modes", microphone_modes()),
        ("voice_settings", voice_settings()),
        ("shortcuts_unavailable", shortcuts_unavailable()),
        ("theme_switch", theme_switch()),
        ("activity_turn", activity_turn()),
        ("action_cards", action_cards()),
        ("first_start", first_start()),
        ("popup_sources", popup_sources()),
        ("popup_screen_look", popup_screen_look()),
        ("popup_file_change", popup_file_change()),
        ("popup_office_changes", popup_office_changes()),
        ("updates", updates()),
        ("upcoming_reminder", upcoming_reminder()),
        ("weather_reading", weather_reading()),
        ("recent_exchanges", recent_exchanges()),
    ]
}

#[cfg(test)]
mod tests {
    /// The HUD replays a fixture by its timestamps and joins it by name: an
    /// event out of order or two streams under one name would show a wrong
    /// state.
    #[test]
    fn scenarios_are_ordered_and_named_once() {
        let all = super::all();
        let mut names: Vec<_> = all.iter().map(|(name, _)| *name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), all.len());
        for (name, events) in all {
            assert!(!events.is_empty(), "{name} is empty");
            for pair in events.windows(2) {
                assert!(pair[0].seq < pair[1].seq, "{name}: seq out of order");
                assert!(pair[0].ts_ms <= pair[1].ts_ms, "{name}: tsMs out of order");
            }
        }
    }

    /// The core publishes these with no turn id (`publish(None, …)` in
    /// `jarvis-core`'s `orchestrator.rs`, `orchestrator/voice.rs`,
    /// `listen.rs`, `profiles.rs`, `orchestrator/settings.rs`, and the
    /// shell's `shortcuts.rs`): a fixture that stamped one would show the
    /// HUD a stream the core never sends.
    #[test]
    fn events_the_core_sends_outside_a_turn_carry_no_turn_id() {
        use crate::event::Event;
        for (name, events) in super::all() {
            for envelope in events {
                if matches!(
                    envelope.event,
                    Event::ModelHealth { .. }
                        | Event::VoiceHealth { .. }
                        | Event::ListenState { .. }
                        | Event::ListenWoke { .. }
                        | Event::ListenPartial { .. }
                        | Event::ProfileChanged { .. }
                        | Event::VoiceOutput { .. }
                        | Event::VoiceMode { .. }
                        | Event::ShortcutsState { .. }
                        | Event::ModelsState { .. }
                        | Event::PopupShown { .. }
                        | Event::PopupClosed { .. }
                        | Event::UpdateState { .. }
                        | Event::UpcomingChanged { .. }
                        | Event::WeatherChanged { .. }
                        | Event::SessionChanged { .. }
                ) {
                    assert_eq!(envelope.turn_id, None, "{name}: seq {}", envelope.seq);
                }
            }
        }
    }

    /// Writes the scenarios as JSON fixtures for the HUD, next to the
    /// TypeScript bindings (`TS_RS_EXPORT_DIR/fixtures`), and checks each one.
    #[test]
    fn export_fixtures() {
        crate::mock::fixtures::write("fixtures", &super::all());
    }
}
