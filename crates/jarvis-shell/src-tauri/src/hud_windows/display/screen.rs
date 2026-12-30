//! The computer's screens as Jarvis names them: one id each, from left to
//! right, and which one the settings choose.

use tauri::{Monitor, PhysicalPosition, PhysicalRect, PhysicalSize};

/// A part of the desktop, in physical pixels. Tauri's `PhysicalRect` cannot be
/// compared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Area {
    pub(crate) position: PhysicalPosition<i32>,
    pub(crate) size: PhysicalSize<u32>,
}

impl Area {
    /// Whether a part of `other` is in it.
    pub(super) fn touches(self, other: Self) -> bool {
        let overlap = |start: i32, length: u32, other_start: i32, other_length: u32| {
            start < other_start.saturating_add_unsigned(other_length)
                && other_start < start.saturating_add_unsigned(length)
        };
        overlap(
            self.position.x,
            self.size.width,
            other.position.x,
            other.size.width,
        ) && overlap(
            self.position.y,
            self.size.height,
            other.position.y,
            other.size.height,
        )
    }
}

impl From<PhysicalRect<i32, u32>> for Area {
    fn from(PhysicalRect { position, size }: PhysicalRect<i32, u32>) -> Self {
        Self { position, size }
    }
}

impl From<Area> for PhysicalRect<i32, u32> {
    fn from(Area { position, size }: Area) -> Self {
        Self { position, size }
    }
}

/// A screen.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Screen {
    /// The system's name for it, unique among the screens read together.
    pub(crate) id: String,
    /// The system's primary screen.
    pub(crate) primary: bool,
    /// All of it, in physical pixels.
    pub(crate) area: Area,
    /// `area` without the task bar or the dock.
    pub(crate) work: Area,
    /// Physical pixels per logical pixel.
    pub(crate) scale: f64,
}

/// What the system says of a screen.
#[derive(Debug, Clone)]
pub(super) struct Reported {
    pub(super) name: Option<String>,
    pub(super) area: Area,
    pub(super) work: Area,
    pub(super) scale: f64,
}

impl From<&Monitor> for Reported {
    fn from(monitor: &Monitor) -> Self {
        Self {
            name: monitor.name().cloned(),
            area: Area {
                position: *monitor.position(),
                size: *monitor.size(),
            },
            work: (*monitor.work_area()).into(),
            scale: monitor.scale_factor(),
        }
    }
}

/// `reported` as Jarvis's screens, from left to right then top to bottom;
/// the primary one starts at `primary`. Windows names each screen apart.
/// Linux gives the model, which two screens may share and some do not have:
/// their place is then added to it.
pub(super) fn identify(
    mut reported: Vec<Reported>,
    primary: Option<PhysicalPosition<i32>>,
) -> Vec<Screen> {
    reported.sort_by_key(|screen| (screen.area.position.x, screen.area.position.y));
    // Screens that show the same thing are one place.
    reported.dedup_by_key(|screen| screen.area.position);
    let names: Vec<Option<String>> = reported
        .iter()
        .map(|screen| screen.name.clone().filter(|name| !name.is_empty()))
        .collect();
    reported
        .into_iter()
        .zip(&names)
        .map(|(screen, name)| {
            let PhysicalPosition { x, y } = screen.area.position;
            let alone = names.iter().filter(|other| *other == name).count() == 1;
            let id = match name {
                Some(name) if alone => name.clone(),
                Some(name) => format!("{name}@{x},{y}"),
                None => format!("@{x},{y}"),
            };
            Screen {
                id,
                primary: primary == Some(screen.area.position),
                area: screen.area,
                work: usable(screen.work, screen.area),
                scale: screen.scale,
            }
        })
        .collect()
}

/// `work`, or the whole `area` from a system that gives no work area.
fn usable(work: Area, area: Area) -> Area {
    let PhysicalSize { width, height } = work.size;
    if width == 0 || height == 0 {
        area
    } else {
        work
    }
}

/// The screen named `wanted`; the primary one when none is chosen or the
/// chosen one is not plugged in; the first where the system names no
/// primary one. `None` with no screen.
pub(super) fn chosen<'a>(screens: &'a [Screen], wanted: Option<&str>) -> Option<&'a Screen> {
    wanted
        .and_then(|id| screens.iter().find(|screen| screen.id == id))
        .or_else(|| screens.iter().find(|screen| screen.primary))
        .or_else(|| screens.first())
}

#[cfg(test)]
mod tests {
    use super::{Area, PhysicalPosition, PhysicalSize, Reported, Screen, chosen, identify};

    fn rect(x: i32, y: i32, width: u32, height: u32) -> Area {
        Area {
            position: PhysicalPosition::new(x, y),
            size: PhysicalSize::new(width, height),
        }
    }

    fn reported(name: Option<&str>, x: i32) -> Reported {
        Reported {
            name: name.map(ToOwned::to_owned),
            area: rect(x, 0, 1920, 1080),
            work: rect(x, 0, 1920, 1040),
            scale: 1.0,
        }
    }

    fn ids(screens: &[Screen]) -> Vec<&str> {
        screens.iter().map(|screen| screen.id.as_str()).collect()
    }

    #[test]
    fn the_screens_go_from_left_to_right() {
        let screens = identify(
            vec![
                reported(Some("B"), 0),
                reported(Some("C"), 1920),
                reported(Some("A"), -1920),
            ],
            Some(PhysicalPosition::new(0, 0)),
        );
        assert_eq!(ids(&screens), ["A", "B", "C"]);
        assert_eq!(
            screens.iter().map(|one| one.primary).collect::<Vec<_>>(),
            [false, true, false]
        );
    }

    #[test]
    fn screens_of_one_model_or_with_no_name_have_ids_apart() {
        let screens = identify(
            vec![
                reported(Some("DELL"), 0),
                reported(Some("DELL"), 1920),
                reported(None, 3840),
                reported(Some(""), 5760),
            ],
            None,
        );
        assert_eq!(
            ids(&screens),
            ["DELL@0,0", "DELL@1920,0", "@3840,0", "@5760,0"]
        );
    }

    #[test]
    fn mirrored_screens_are_one() {
        let both = vec![reported(Some("DELL"), 0), reported(Some("DELL"), 0)];
        assert_eq!(ids(&identify(both, None)), ["DELL"]);
    }

    #[test]
    fn a_window_beside_a_screen_does_not_touch_it() {
        let screen = rect(0, 0, 1920, 1080);
        assert!(screen.touches(rect(1919, 1079, 100, 100)));
        assert!(screen.touches(rect(-99, 0, 100, 100)));
        assert!(!screen.touches(rect(1920, 0, 100, 100)));
        assert!(!screen.touches(rect(0, -100, 100, 100)));
    }

    #[test]
    fn a_missing_screen_gives_way_to_the_primary_one() {
        let screens = identify(
            vec![reported(Some("A"), 0), reported(Some("B"), 1920)],
            Some(PhysicalPosition::new(1920, 0)),
        );
        let id = |wanted| chosen(&screens, wanted).map(|screen| screen.id.as_str());
        assert_eq!(id(Some("A")), Some("A"));
        assert_eq!(id(Some("unplugged")), Some("B"));
        assert_eq!(id(None), Some("B"));
    }

    #[test]
    fn with_no_primary_screen_the_first_stands_in() {
        let screens = identify(vec![reported(Some("A"), 0), reported(Some("B"), 9)], None);
        assert_eq!(chosen(&screens, None).map(|one| one.id.as_str()), Some("A"));
        assert_eq!(chosen(&[], None), None);
    }

    #[test]
    fn a_screen_with_no_work_area_is_used_whole() {
        let mut one = reported(Some("A"), 0);
        one.work = rect(0, 0, 0, 0);
        assert_eq!(identify(vec![one], None)[0].work, rect(0, 0, 1920, 1080));
    }
}
