//! Where the orb's window sits: at the bottom right of the primary
//! screen, away from its task bar or dock.

use tauri::utils::config::WindowConfig;
use tauri::{
    LogicalSize, Manager, PhysicalPosition, PhysicalRect, PhysicalSize, Runtime, WebviewWindow,
};

/// Space between the orb's window and the edges of the work area, in
/// logical pixels: the mockup's 40 px to the orb, less the window's own
/// margin around it (96 px for an 80 px orb).
const ORB_MARGIN: f64 = 32.0;

/// Where a window of `size` sits `margin` away from the bottom right corner
/// of `area`, the screen without its task bar or dock.
fn bottom_right(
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

/// The size of `window` as configured, on a screen of `scale`. The orb has no
/// frame, so it is its outer size too. Never asked of the window: tao 0.38
/// on Linux answers a position until GTK's first `configure` event, which
/// comes after the setup.
fn configured_size(window: &WindowConfig, scale: f64) -> PhysicalSize<u32> {
    LogicalSize::new(window.width, window.height).to_physical(scale)
}

/// Moves `orb` to the bottom right of the primary screen. A failure is
/// logged: the orb then opens where the system puts it. Wayland lets no
/// application place its windows (ADR-0044).
pub(super) fn place<R: Runtime>(orb: &WebviewWindow<R>) {
    let placed = (|| -> tauri::Result<bool> {
        let Some(monitor) = orb.primary_monitor()? else {
            return Ok(false);
        };
        let config = orb.config();
        let Some(window) = config
            .app
            .windows
            .iter()
            .find(|window| window.label == orb.label())
        else {
            return Err(tauri::Error::WindowNotFound);
        };
        let scale = monitor.scale_factor();
        let size = configured_size(window, scale);
        let margin = ORB_MARGIN * scale;
        // Rounded and non-negative: a margin of a few dozen pixels.
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a margin of a few dozen pixels, rounded and positive"
        )]
        let margin = margin.round().max(0.0) as u32;
        orb.set_position(bottom_right(*monitor.work_area(), size, margin))?;
        Ok(true)
    })();
    match placed {
        Ok(true) => {}
        Ok(false) => tracing::warn!("no primary screen to place the orb on"),
        Err(err) => tracing::warn!(error = %err, "the orb could not be placed"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud_windows::names::ORB_WINDOW;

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
    fn the_orb_is_placed_by_its_configured_size() {
        let config: tauri::Config =
            serde_json::from_str(include_str!("../../tauri.conf.json")).unwrap();
        let orb = config
            .app
            .windows
            .iter()
            .find(|window| window.label == ORB_WINDOW)
            .unwrap();
        assert_eq!(configured_size(orb, 1.0), PhysicalSize::new(96, 96));
        assert_eq!(configured_size(orb, 1.5), PhysicalSize::new(144, 144));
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
}
