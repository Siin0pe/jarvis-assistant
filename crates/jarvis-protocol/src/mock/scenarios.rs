//! Scripted event streams, as the core would publish them, for the HUD and
//! the CLI to work without the core. `cargo test` writes them as JSON
//! fixtures next to the TypeScript bindings.

use crate::event::EventEnvelope;

mod idle;
mod script;
mod turns;

pub use idle::{idle_events, reminder_notice};
pub use turns::{failed_turn, full_turn, interrupted_turn, permission_ask};

/// Every scenario, by fixture name.
#[must_use]
pub fn all() -> Vec<(&'static str, Vec<EventEnvelope>)> {
    vec![
        ("full_turn", full_turn()),
        ("permission_ask", permission_ask()),
        ("interrupted_turn", interrupted_turn()),
        ("reminder_notice", reminder_notice()),
        ("failed_turn", failed_turn()),
        ("idle_events", idle_events()),
    ]
}

#[cfg(test)]
mod tests {
    /// Writes the scenarios as JSON fixtures for the HUD, next to the
    /// TypeScript bindings (`TS_RS_EXPORT_DIR/fixtures`).
    #[test]
    fn export_fixtures() {
        let Some(dir) = std::env::var_os("TS_RS_EXPORT_DIR") else {
            return;
        };
        let dir = std::path::Path::new(&dir).join("fixtures");
        std::fs::create_dir_all(&dir).unwrap();
        for (name, events) in super::all() {
            let json = serde_json::to_string_pretty(&events).unwrap();
            std::fs::write(dir.join(format!("{name}.json")), json + "\n").unwrap();
        }
    }
}
