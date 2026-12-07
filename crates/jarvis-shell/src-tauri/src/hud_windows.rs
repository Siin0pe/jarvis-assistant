//! The HUD's two windows (JAR-136), declared in `tauri.conf.json`: `main`
//! for the full screen, settings, history and first launch, and `orb`, the
//! reduced window. The HUD switches between them itself; the shell places
//! the orb at the bottom right of the primary screen, ends Jarvis when the
//! main window is closed (the hidden orb would otherwise keep it running
//! with no way back), and turns a close of the orb (Alt+F4 once focused)
//! into a way back to the main window.

use jarvis_protocol::Command;
use tauri::{
    AppHandle, Manager, PhysicalPosition, PhysicalRect, PhysicalSize, Runtime, Window, WindowEvent,
};

/// The main window's label.
pub(crate) const MAIN_WINDOW: &str = "main";
/// The reduced window's label.
pub(crate) const ORB_WINDOW: &str = "orb";
/// Space between the orb's window and the edges of the work area, in
/// logical pixels: the mockup's 40 px to the orb, less the window's own
/// margin around it (96 px for an 80 px orb).
const ORB_MARGIN: f64 = 32.0;

/// Where a window of `size` sits `margin` away from the bottom right corner
/// of `area`, the screen without its task bar or dock.
pub(crate) fn bottom_right(
    area: PhysicalRect<i32, u32>,
    size: PhysicalSize<u32>,
    margin: u32,
) -> PhysicalPosition<i32> {
    let edge = |start: i32, length: u32, inner: u32| {
        let room = i64::from(length) - i64::from(inner) - i64::from(margin);
        let at = i64::from(start) + room.max(0);
        // A work area lies within `i32` coordinates; clamp rather than wrap.
        i32::try_from(at).unwrap_or(if at < 0 { i32::MIN } else { i32::MAX })
    };
    PhysicalPosition::new(
        edge(area.position.x, area.size.width, size.width),
        edge(area.position.y, area.size.height, size.height),
    )
}

/// Moves the orb's window to the bottom right of the primary screen. A
/// failure is logged: the orb then opens where the system puts it.
/// Wayland lets no application place its windows (ADR-0044).
pub(crate) fn place_orb<R: Runtime>(app: &AppHandle<R>) {
    let Some(orb) = app.get_webview_window(ORB_WINDOW) else {
        tracing::warn!("the orb window is missing");
        return;
    };
    let placed = (|| -> tauri::Result<bool> {
        let Some(monitor) = orb.primary_monitor()? else {
            return Ok(false);
        };
        let margin = ORB_MARGIN * monitor.scale_factor();
        // Rounded and non-negative: a margin of a few dozen pixels.
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a margin of a few dozen pixels, rounded and positive"
        )]
        let margin = margin.round().max(0.0) as u32;
        let size = orb.outer_size()?;
        orb.set_position(bottom_right(*monitor.work_area(), size, margin))?;
        Ok(true)
    })();
    match placed {
        Ok(true) => {}
        Ok(false) => tracing::warn!("no primary screen to place the orb on"),
        Err(err) => tracing::warn!(error = %err, "the orb could not be placed"),
    }
}

/// What the shell does for a window event.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum WindowAction {
    /// Nothing.
    None,
    /// End Jarvis: the main window is gone.
    Exit,
    /// Keep the orb's window, show the main one and hide the orb: closing
    /// the orb would leave Jarvis running with no window.
    Restore,
}

/// How a window is going away.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Closing {
    /// The user asks to close it (a close button, Alt+F4).
    Requested,
    /// It is gone.
    Destroyed,
}

/// What `closing` the window `label` asks of the shell.
pub(crate) fn action(label: &str, closing: Closing) -> WindowAction {
    match (label, closing) {
        (MAIN_WINDOW, Closing::Destroyed) => WindowAction::Exit,
        (ORB_WINDOW, Closing::Requested) => WindowAction::Restore,
        _ => WindowAction::None,
    }
}

/// Applies [`action`] to an event of `window`.
pub(crate) fn on_event<R: Runtime>(window: &Window<R>, event: &WindowEvent) {
    let closing = match event {
        WindowEvent::CloseRequested { api, .. } => {
            if action(window.label(), Closing::Requested) == WindowAction::Restore {
                api.prevent_close();
            }
            Closing::Requested
        }
        WindowEvent::Destroyed => Closing::Destroyed,
        _ => return,
    };
    match action(window.label(), closing) {
        WindowAction::None => {}
        WindowAction::Exit => window.app_handle().exit(0),
        WindowAction::Restore => {
            let shown = window
                .app_handle()
                .get_webview_window(MAIN_WINDOW)
                .map(|main| main.show().and_then(|()| main.set_focus()));
            match shown {
                Some(Ok(())) => {
                    if let Err(err) = window.hide() {
                        tracing::warn!(error = %err, "the orb could not be hidden");
                    }
                }
                Some(Err(err)) => {
                    tracing::warn!(error = %err, "the main window could not be shown");
                }
                None => tracing::warn!("the main window is missing"),
            }
        }
    }
}

/// Whether the window `label` may send `command`: the orb reports its
/// visibility, closes a notice shown by it (JAR-148) and answers the
/// approval card shown by it (JAR-147); the main window sends any command. A
/// notice's buttons run a plugin's tool (`tool.run`): they stay in the main
/// window.
pub(crate) fn may_send(label: &str, command: &Command) -> bool {
    label != ORB_WINDOW
        || matches!(
            command,
            Command::HudVisibility { .. }
                | Command::NoticeDismiss { .. }
                | Command::PermissionDecide { .. }
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(x: i32, y: i32, width: u32, height: u32) -> PhysicalRect<i32, u32> {
        PhysicalRect {
            position: PhysicalPosition::new(x, y),
            size: PhysicalSize::new(width, height),
        }
    }

    #[test]
    fn the_orb_sits_at_the_bottom_right_of_the_work_area() {
        // A 1920 × 1080 screen with a 40 px task bar at the bottom.
        let at = bottom_right(area(0, 0, 1920, 1040), PhysicalSize::new(96, 96), 32);
        assert_eq!(at, PhysicalPosition::new(1920 - 96 - 32, 1040 - 96 - 32));
    }

    #[test]
    fn the_work_area_can_start_away_from_zero() {
        // A dock on the left, or a primary screen right of another one.
        let at = bottom_right(area(-1280, 25, 1280, 775), PhysicalSize::new(192, 192), 64);
        assert_eq!(
            at,
            PhysicalPosition::new(-1280 + 1280 - 192 - 64, 25 + 775 - 192 - 64)
        );
    }

    #[test]
    fn a_window_larger_than_the_area_starts_at_its_corner() {
        let at = bottom_right(area(10, 20, 50, 50), PhysicalSize::new(96, 96), 32);
        assert_eq!(at, PhysicalPosition::new(10, 20));
    }

    #[test]
    fn only_the_main_window_closed_ends_jarvis() {
        assert_eq!(action(MAIN_WINDOW, Closing::Destroyed), WindowAction::Exit);
        assert_eq!(action(ORB_WINDOW, Closing::Destroyed), WindowAction::None);
    }

    #[test]
    fn closing_the_orb_brings_the_main_window_back() {
        assert_eq!(
            action(ORB_WINDOW, Closing::Requested),
            WindowAction::Restore
        );
        // The main window closes as any window does.
        assert_eq!(action(MAIN_WINDOW, Closing::Requested), WindowAction::None);
    }

    #[test]
    fn the_orb_only_reports_its_visibility_closes_notices_and_answers_cards() {
        let visibility = Command::HudVisibility { visible: true };
        assert!(may_send(ORB_WINDOW, &visibility));
        let dismiss = Command::NoticeDismiss {
            id: jarvis_protocol::NoticeId::new("notice-1"),
        };
        assert!(may_send(ORB_WINDOW, &dismiss));
        let decide = Command::PermissionDecide {
            plan_id: jarvis_protocol::PlanId::new("plan-1"),
            decision: jarvis_protocol::UserDecision::AllowOnce,
            rejected: Vec::new(),
        };
        assert!(may_send(ORB_WINDOW, &decide));
        let run = Command::ToolRun {
            plugin_id: jarvis_protocol::PluginId::new("jarvis.reminders"),
            tool: "reminders.done".into(),
            arguments: serde_json::json!({ "id": "rem-1" }),
            label: "C'est fait".into(),
        };
        assert!(!may_send(ORB_WINDOW, &run));
        assert!(!may_send(ORB_WINDOW, &Command::Status));
        assert!(!may_send(ORB_WINDOW, &Command::SpeechStop));
        assert!(may_send(MAIN_WINDOW, &Command::Status));
    }
}
