//! The resolutions and the window sizes offered for a screen: the common
//! ones it holds, each leaving the page at least the size the HUD is
//! designed for.

use jarvis_protocol::{PixelSize, ScreenInfo};
use tauri::PhysicalSize;

use super::screen::Screen;

/// The common screen sizes, largest first: VESA's and the consumer ones
/// from 1024 × 768 to 4K, 16:9, 16:10, 4:3 and 21:9 (ADR-0247).
const COMMON: [(u32, u32); 14] = [
    (3840, 2160),
    (3440, 1440),
    (2560, 1600),
    (2560, 1440),
    (2560, 1080),
    (1920, 1200),
    (1920, 1080),
    (1680, 1050),
    (1600, 900),
    (1440, 900),
    (1366, 768),
    (1280, 800),
    (1280, 720),
    (1024, 768),
];

/// The smallest page the HUD is drawn for, in logical pixels: `minWidth`
/// and `minHeight` of the main window in `tauri.conf.json`.
pub(super) const SMALLEST_PAGE: (f64, f64) = (960.0, 600.0);

/// Height kept for a window's title bar, in logical pixels: Windows 11's is
/// 32, GNOME's 37.
pub(super) const TITLE_BAR: f64 = 40.0;

/// How far a resolution's proportions may be from the screen's: 1366 × 768
/// is offered as 16:9, 16:10 is not.
const SAME_SHAPE: f64 = 0.01;

/// What `display.screens` says of `screen`, `current` when Jarvis takes it;
/// `None` for one of no size.
pub(super) fn describe(screen: &Screen, current: bool) -> Option<ScreenInfo> {
    let PhysicalSize { width, height } = screen.area.size;
    Some(ScreenInfo {
        // A copy: the answer owns its id.
        id: screen.id.clone(),
        size: PixelSize::new(width, height)?,
        primary: screen.primary,
        current,
        resolutions: offered(|width, height| is_resolution(screen, width, height)),
        window_sizes: offered(|width, height| is_window(screen, width, height)),
    })
}

fn offered(fits: impl Fn(u32, u32) -> bool) -> Vec<PixelSize> {
    COMMON
        .into_iter()
        .filter(|&(width, height)| fits(width, height))
        .filter_map(|(width, height)| PixelSize::new(width, height))
        .collect()
}

/// Whether the HUD drawn for `width` × `height` fills `screen`: smaller, of
/// the same shape, the page large enough.
fn is_resolution(screen: &Screen, width: u32, height: u32) -> bool {
    let whole = screen.area.size;
    let shape = |width: u32, height: u32| f64::from(width) / f64::from(height);
    let full = shape(whole.width, whole.height);
    width < whole.width
        && height < whole.height
        && (shape(width, height) / full - 1.0).abs() <= SAME_SHAPE
        && holds_the_page(screen.scale, width, height)
}

/// Whether a window of `width` × `height` and its title bar fit on `screen`
/// beside its task bar.
fn is_window(screen: &Screen, width: u32, height: u32) -> bool {
    width < screen.work.size.width
        && f64::from(height) + TITLE_BAR * screen.scale <= f64::from(screen.work.size.height)
        && holds_the_page(screen.scale, width, height)
}

fn holds_the_page(scale: f64, width: u32, height: u32) -> bool {
    f64::from(width) / scale >= SMALLEST_PAGE.0 && f64::from(height) / scale >= SMALLEST_PAGE.1
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::CommandOutcome;
    use jarvis_protocol::mock::outcomes;
    use tauri::PhysicalPosition;

    use super::super::screen::Area;
    use super::{PhysicalSize, PixelSize, SMALLEST_PAGE, Screen, ScreenInfo, describe};

    fn screen(id: &str, (width, height): (u32, u32), bar: u32, scale: f64) -> Screen {
        let position = PhysicalPosition::new(0, 0);
        Screen {
            id: id.to_owned(),
            primary: id.ends_with('1'),
            area: Area {
                position,
                size: PhysicalSize::new(width, height),
            },
            work: Area {
                position,
                size: PhysicalSize::new(width, height - bar),
            },
            scale,
        }
    }

    fn pairs(sizes: &[PixelSize]) -> Vec<(u32, u32)> {
        sizes
            .iter()
            .map(|size| (size.width.get(), size.height.get()))
            .collect()
    }

    #[test]
    fn the_hud_s_demo_answers_what_the_shell_offers() {
        let CommandOutcome::Screens { screens, .. } = outcomes::display_screens() else {
            unreachable!("the mock of `display.screens` answers screens");
        };
        let offered: Vec<ScreenInfo> = [
            screen(r"\\.\DISPLAY1", (1920, 1080), 40, 1.0),
            screen(r"\\.\DISPLAY2", (2560, 1440), 40, 1.0),
        ]
        .iter()
        .filter_map(|screen| describe(screen, screen.primary))
        .collect();
        assert_eq!(offered, screens);
    }

    #[test]
    fn a_scaled_screen_offers_no_size_too_small_for_the_page() {
        // 4K at 200 %: 1920 × 1080 is a page of 960 × 540, too low.
        let info = describe(&screen("1", (3840, 2160), 80, 2.0), true).unwrap();
        assert_eq!(pairs(&info.resolutions), [(2560, 1440)]);
        assert_eq!(
            pairs(&info.window_sizes),
            [(3440, 1440), (2560, 1600), (2560, 1440), (1920, 1200),]
        );
    }

    #[test]
    fn a_resolution_keeps_the_screen_s_shape() {
        let info = describe(&screen("1", (1920, 1200), 40, 1.0), true).unwrap();
        assert_eq!(
            pairs(&info.resolutions),
            [(1680, 1050), (1440, 900), (1280, 800)]
        );
    }

    #[test]
    fn the_smallest_page_is_the_main_window_s_smallest_size() {
        let config: tauri::Config =
            serde_json::from_str(include_str!("../../../tauri.conf.json")).unwrap();
        let main = &config.app.windows[0];
        assert_eq!(main.min_width, Some(SMALLEST_PAGE.0));
        assert_eq!(main.min_height, Some(SMALLEST_PAGE.1));
    }
}
