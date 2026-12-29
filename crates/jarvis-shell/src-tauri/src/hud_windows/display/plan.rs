//! What the settings « Affichage » ask of the main window on a screen, and
//! the steps from one such place to the next. Values only: `display` runs
//! the steps on the window.

use jarvis_protocol::{DisplayMode, DisplaySettings, PixelSize};
use tauri::{LogicalSize, PhysicalPosition, PhysicalSize};

use super::screen::{Area, Screen};
use super::sizes::{SMALLEST_PAGE, TITLE_BAR};

/// The main window's place and how much its page is enlarged.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Plan {
    place: Place,
    zoom: f64,
}

/// Where the main window is.
#[derive(Debug, Clone, PartialEq)]
enum Place {
    /// Over the whole of a screen.
    Fill { screen: Area, scale: f64 },
    /// On a screen's work area, with no frame.
    Borderless { work: Area, scale: f64 },
    /// In a frame.
    Window {
        screen: Area,
        /// The size asked, before it is cut to the screen.
        asked: PhysicalSize<u32>,
        at: PhysicalPosition<i32>,
        size: PhysicalSize<u32>,
        scale: f64,
    },
}

/// One change to the main window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Step {
    /// Leave full screen, and a window maximized by the user.
    LeaveFullScreen,
    /// Show the window's frame, or take it away.
    Frame(bool),
    /// Move its top left corner.
    MoveTo(PhysicalPosition<i32>),
    /// Set its inner size.
    Resize(PhysicalSize<u32>),
    /// Fill the screen that starts there.
    FillAt(PhysicalPosition<i32>),
    /// Enlarge the page.
    Zoom(f64),
}

impl Plan {
    /// What `settings` ask on `screen`, a window with no size chosen opening
    /// at `default`.
    pub(super) fn of(
        settings: &DisplaySettings,
        screen: &Screen,
        default: LogicalSize<f64>,
    ) -> Self {
        let place = match settings.mode {
            DisplayMode::Fullscreen => Place::Fill {
                screen: screen.area,
                scale: screen.scale,
            },
            DisplayMode::Borderless => Place::Borderless {
                work: screen.work,
                scale: screen.scale,
            },
            DisplayMode::Windowed => {
                let size = settings
                    .window_size
                    .map_or_else(|| default.to_physical(screen.scale), physical);
                window(screen, size)
            }
        };
        let zoom = match settings.mode {
            DisplayMode::Fullscreen => zoom(settings.resolution, screen, screen.area.size),
            DisplayMode::Borderless => zoom(settings.resolution, screen, screen.work.size),
            DisplayMode::Windowed => 1.0,
        };
        Self { place, zoom }
    }

    /// The steps to this plan from `before`, the last one applied. A window
    /// the user moved or resized since stays as they left it: only a change
    /// of what is asked moves it.
    pub(super) fn steps(&self, before: Option<&Self>) -> Vec<Step> {
        let mut steps = Vec::new();
        if !before.is_some_and(|before| before.place.asks_the_same(&self.place)) {
            steps.extend(self.place.steps());
        }
        if before.is_none_or(|before| before.zoom.to_bits() != self.zoom.to_bits()) {
            steps.push(Step::Zoom(self.zoom));
        }
        steps
    }

    /// The steps for the window created hidden at start, where the
    /// configuration does not already create it where it goes. A system may
    /// show a window made to fill the screen, so it is only brought to its
    /// screen, and fills it once shown.
    pub(super) fn steps_at_start(&self) -> Vec<Step> {
        let mut steps = match self.place {
            Place::Fill { screen, scale } => enter(screen, scale).to_vec(),
            Place::Borderless { .. } | Place::Window { .. } => self.place.steps(),
        };
        steps.push(Step::Zoom(self.zoom));
        steps
    }
}

impl Place {
    /// Whether `other` asks for the same place. A window's exact position
    /// and the size it is cut to depend on the task bar, which may come and
    /// go: not a reason to move it.
    fn asks_the_same(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::Window { screen, asked, .. },
                Self::Window {
                    screen: other_screen,
                    asked: other_asked,
                    ..
                },
            ) => screen == other_screen && asked == other_asked,
            _ => self == other,
        }
    }

    fn steps(&self) -> Vec<Step> {
        let mut steps = vec![Step::LeaveFullScreen];
        match *self {
            Self::Fill { screen, scale } => {
                steps.extend(enter(screen, scale));
                steps.push(Step::FillAt(screen.position));
            }
            Self::Borderless { work, scale } => {
                steps.push(Step::Frame(false));
                steps.extend(enter(work, scale));
                steps.extend([Step::Resize(work.size), Step::MoveTo(work.position)]);
            }
            Self::Window {
                screen,
                at,
                size,
                scale,
                ..
            } => {
                steps.push(Step::Frame(true));
                steps.extend(enter(screen, scale));
                steps.extend([Step::Resize(size), Step::MoveTo(at)]);
            }
        }
        steps
    }
}

/// Brings a window well inside `area`, on a screen of `scale`, at the
/// smallest size it takes: its last size is set after. Windows resizes a
/// window by the ratio of the scales once most of it is on a screen of
/// another scale, full screen included, so that must happen before.
fn enter(area: Area, scale: f64) -> [Step; 2] {
    let size: PhysicalSize<u32> =
        LogicalSize::new(SMALLEST_PAGE.0, SMALLEST_PAGE.1).to_physical(scale);
    [Step::Resize(size), Step::MoveTo(centred(area, size))]
}

/// Where a window of `size` is in the middle of `area`, at its corner when it
/// is larger.
fn centred(area: Area, size: PhysicalSize<u32>) -> PhysicalPosition<i32> {
    let middle = |start: i32, room: u32, taken: u32| {
        start.saturating_add_unsigned(room.saturating_sub(taken) / 2)
    };
    PhysicalPosition::new(
        middle(area.position.x, area.size.width, size.width),
        middle(area.position.y, area.size.height, size.height),
    )
}

fn physical(size: PixelSize) -> PhysicalSize<u32> {
    PhysicalSize::new(size.width.get(), size.height.get())
}

/// A window of the size `asked`, centred on `screen`'s work area and cut to
/// it, its title bar always inside.
fn window(screen: &Screen, asked: PhysicalSize<u32>) -> Place {
    let title_bar = LogicalSize::new(0.0, TITLE_BAR)
        .to_physical::<u32>(screen.scale)
        .height;
    let work = screen.work;
    let size = PhysicalSize::new(
        asked.width.min(work.size.width),
        asked
            .height
            .min(work.size.height.saturating_sub(title_bar).max(1)),
    );
    let framed = PhysicalSize::new(size.width, size.height.saturating_add(title_bar));
    Place::Window {
        screen: screen.area,
        asked,
        at: centred(work, framed),
        size,
        scale: screen.scale,
    }
}

/// How much to enlarge a page that covers `covered` of `screen`, for Jarvis
/// to look as on a screen of `resolution`: never smaller than at the
/// screen's own, nor so large that the page has less room than it needs (a
/// resolution kept from a larger screen).
fn zoom(resolution: Option<PixelSize>, screen: &Screen, covered: PhysicalSize<u32>) -> f64 {
    let Some(resolution) = resolution else {
        return 1.0;
    };
    let ratio = |whole: u32, part: f64| f64::from(whole) / part;
    let wanted = ratio(screen.area.size.width, f64::from(resolution.width.get())).min(ratio(
        screen.area.size.height,
        f64::from(resolution.height.get()),
    ));
    let largest = ratio(covered.width, SMALLEST_PAGE.0 * screen.scale)
        .min(ratio(covered.height, SMALLEST_PAGE.1 * screen.scale));
    wanted.min(largest).max(1.0)
}

#[cfg(test)]
mod tests {
    use super::{
        Area, DisplayMode, DisplaySettings, LogicalSize, PhysicalPosition, PhysicalSize, PixelSize,
        Plan, Screen, Step,
    };

    const DEFAULT: LogicalSize<f64> = LogicalSize::new(1280.0, 800.0);

    fn rect(x: i32, y: i32, width: u32, height: u32) -> Area {
        Area {
            position: PhysicalPosition::new(x, y),
            size: PhysicalSize::new(width, height),
        }
    }

    /// 2560 × 1440 on the right of a Full HD screen, a 40 px task bar.
    fn right() -> Screen {
        Screen {
            id: "right".to_owned(),
            primary: false,
            area: rect(1920, 0, 2560, 1440),
            work: rect(1920, 0, 2560, 1400),
            scale: 1.0,
        }
    }

    fn settings(mode: DisplayMode) -> DisplaySettings {
        DisplaySettings {
            mode,
            ..DisplaySettings::default()
        }
    }

    fn plan(settings: &DisplaySettings, screen: &Screen) -> Plan {
        Plan::of(settings, screen, DEFAULT)
    }

    /// The last size and place `steps` give the window.
    fn ends(steps: &[Step]) -> (PhysicalSize<u32>, PhysicalPosition<i32>) {
        let size = steps.iter().rev().find_map(|step| match step {
            Step::Resize(size) => Some(*size),
            _ => None,
        });
        let at = steps.iter().rev().find_map(|step| match step {
            Step::MoveTo(at) => Some(*at),
            _ => None,
        });
        (size.unwrap(), at.unwrap())
    }

    #[test]
    fn full_screen_covers_the_whole_screen_and_borderless_leaves_the_task_bar() {
        let full = plan(&settings(DisplayMode::Fullscreen), &right()).steps(None);
        assert!(full.contains(&Step::FillAt(PhysicalPosition::new(1920, 0))));
        let borderless = plan(&settings(DisplayMode::Borderless), &right()).steps(None);
        assert!(borderless.contains(&Step::Frame(false)));
        assert_eq!(
            ends(&borderless),
            (
                PhysicalSize::new(2560, 1400),
                PhysicalPosition::new(1920, 0)
            )
        );
    }

    #[test]
    fn a_window_enters_its_screen_small_before_it_takes_its_size() {
        // From a screen of another scale, Windows resizes it as it enters.
        let scaled = Screen {
            scale: 2.0,
            ..right()
        };
        for mode in [
            DisplayMode::Fullscreen,
            DisplayMode::Borderless,
            DisplayMode::Windowed,
        ] {
            let steps = plan(&settings(mode), &scaled).steps(None);
            assert_eq!(steps[0], Step::LeaveFullScreen, "{mode:?}");
            let small = PhysicalSize::new(1920, 1200);
            let entry = steps
                .iter()
                .position(|step| *step == Step::Resize(small))
                .unwrap();
            let Step::MoveTo(at) = steps[entry + 1] else {
                panic!("{mode:?}: {steps:?}");
            };
            assert!(at.x >= 1920 && at.x + 1920 <= 1920 + 2560, "{mode:?}");
            // What gives the last size comes after.
            assert!(
                matches!(steps[entry + 2], Step::Resize(_) | Step::FillAt(_)),
                "{mode:?}"
            );
        }
    }

    #[test]
    fn a_window_opens_framed_in_the_middle_of_its_screen() {
        let steps = plan(&settings(DisplayMode::Windowed), &right()).steps(None);
        assert!(steps.contains(&Step::Frame(true)));
        assert_eq!(
            ends(&steps),
            (
                PhysicalSize::new(1280, 800),
                PhysicalPosition::new(1920 + 640, (1400 - 840) / 2)
            )
        );
    }

    #[test]
    fn a_window_larger_than_its_screen_is_cut_to_it_title_bar_included() {
        let large = DisplaySettings {
            window_size: PixelSize::new(3840, 2160),
            ..settings(DisplayMode::Windowed)
        };
        assert_eq!(
            ends(&plan(&large, &right()).steps(None)),
            (
                PhysicalSize::new(2560, 1360),
                PhysicalPosition::new(1920, 0)
            )
        );
    }

    #[test]
    fn the_default_window_follows_the_screen_s_scale() {
        let screen = Screen {
            scale: 1.5,
            ..right()
        };
        let steps = plan(&settings(DisplayMode::Windowed), &screen).steps(None);
        assert_eq!(ends(&steps).0, PhysicalSize::new(1920, 1200));
    }

    #[test]
    fn a_smaller_resolution_enlarges_the_page_alone() {
        let own = plan(&settings(DisplayMode::Fullscreen), &right());
        let smaller = DisplaySettings {
            resolution: PixelSize::new(1280, 720),
            ..settings(DisplayMode::Fullscreen)
        };
        assert_eq!(
            plan(&smaller, &right()).steps(Some(&own)),
            [Step::Zoom(2.0)]
        );
    }

    #[test]
    fn a_resolution_kept_from_another_screen_leaves_the_page_its_room() {
        let of = |width, height, screen: &Screen| {
            let asked = DisplaySettings {
                resolution: PixelSize::new(width, height),
                ..settings(DisplayMode::Fullscreen)
            };
            plan(&asked, screen).zoom
        };
        let same = |zoom: f64, expected: f64| (zoom - expected).abs() < 1e-9;
        // Larger than the screen: its own.
        assert!(same(of(3840, 2160, &right()), 1.0));
        // Too small: 1440 / 600.
        assert!(same(of(640, 480, &right()), 2.4));
        // At 200 %, half of that.
        let scaled = Screen {
            scale: 2.0,
            ..right()
        };
        assert!(same(of(1280, 720, &scaled), 1.2));
    }

    #[test]
    fn nothing_changes_while_nothing_new_is_asked() {
        for mode in [
            DisplayMode::Fullscreen,
            DisplayMode::Borderless,
            DisplayMode::Windowed,
        ] {
            let plan = plan(&settings(mode), &right());
            assert!(plan.steps(Some(&plan)).is_empty(), "{mode:?}");
        }
    }

    #[test]
    fn a_task_bar_that_moves_moves_the_borderless_window_never_the_framed_one() {
        let bar_hidden = Screen {
            work: rect(1920, 0, 2560, 1440),
            ..right()
        };
        let steps = |asked: &DisplaySettings| {
            let before = plan(asked, &right());
            plan(asked, &bar_hidden).steps(Some(&before))
        };
        assert_eq!(steps(&settings(DisplayMode::Fullscreen)), []);
        // One whose height the bar cuts too.
        for window_size in [None, PixelSize::new(1920, 1440)] {
            let framed = DisplaySettings {
                window_size,
                ..settings(DisplayMode::Windowed)
            };
            assert_eq!(steps(&framed), []);
        }
        assert_eq!(
            ends(&steps(&settings(DisplayMode::Borderless))).0,
            PhysicalSize::new(2560, 1440)
        );
    }

    #[test]
    fn at_start_the_hidden_window_is_never_made_to_fill_a_screen() {
        let full = plan(&settings(DisplayMode::Fullscreen), &right()).steps_at_start();
        assert!(!full.iter().any(|step| matches!(step, Step::FillAt(_))));
        assert_eq!(ends(&full).1, PhysicalPosition::new(1920 + 800, 420));
        let framed = plan(&settings(DisplayMode::Windowed), &right());
        assert_eq!(framed.steps_at_start(), framed.steps(None));
    }
}
