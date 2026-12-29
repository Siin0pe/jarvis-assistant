//! The answer to `display.screens`.

use crate::command::CommandOutcome;
use crate::display::{PixelSize, ScreenInfo};

/// Two screens, both at 100 %: a Full HD one, the primary, and a larger one
/// on its right. Their sizes are those the shell offers for them.
#[must_use]
pub fn display_screens() -> CommandOutcome {
    let screens = [
        (
            r"\\.\DISPLAY1",
            (1920, 1080),
            true,
            &[(1600, 900), (1366, 768), (1280, 720)][..],
            &[
                (1600, 900),
                (1440, 900),
                (1366, 768),
                (1280, 800),
                (1280, 720),
                (1024, 768),
            ][..],
        ),
        (
            r"\\.\DISPLAY2",
            (2560, 1440),
            false,
            &[(1920, 1080), (1600, 900), (1366, 768), (1280, 720)],
            &[
                (1920, 1200),
                (1920, 1080),
                (1680, 1050),
                (1600, 900),
                (1440, 900),
                (1366, 768),
                (1280, 800),
                (1280, 720),
                (1024, 768),
            ],
        ),
    ];
    CommandOutcome::Screens {
        screens: screens
            .into_iter()
            .filter_map(|(id, (width, height), primary, resolutions, windows)| {
                Some(ScreenInfo {
                    id: id.to_owned(),
                    size: PixelSize::new(width, height)?,
                    primary,
                    current: primary,
                    resolutions: sizes(resolutions),
                    window_sizes: sizes(windows),
                })
            })
            .collect(),
        placeable: true,
    }
}

fn sizes(list: &[(u32, u32)]) -> Vec<PixelSize> {
    list.iter()
        .filter_map(|&(width, height)| PixelSize::new(width, height))
        .collect()
}
