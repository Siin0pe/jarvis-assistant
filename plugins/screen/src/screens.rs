//! The user's screens: each one's number, name and place on the desktop,
//! and which of them a look captures.

use std::num::NonZeroU32;

use serde_json::Value;

/// The longest screen name the model reads: a monitor's name comes from its
/// EDID, whose display product name descriptor holds 13 characters (VESA
/// E-EDID 1.4); the margin covers a system's own label.
const NAME_CHARS: usize = 32;

/// One screen, as the system reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Display {
    /// The system's own name for the screen, which the capture finds it by
    /// (`\\.\DISPLAY2` on Windows).
    pub(crate) id: String,
    /// The monitor's name, shown to the model.
    pub(crate) name: String,
    /// Left edge on the desktop, in pixels; negative left of the primary screen.
    pub(crate) x: i32,
    /// Top edge on the desktop, in pixels; negative above the primary screen.
    pub(crate) y: i32,
    /// Width, in pixels.
    pub(crate) width: u32,
    /// Height, in pixels.
    pub(crate) height: u32,
    /// Whether it is the primary screen.
    pub(crate) primary: bool,
    /// Whether the active window is on it.
    pub(crate) active: bool,
}

/// The screens numbered from 1, left to right then top to bottom, so the
/// numbers follow the desk and stay the same between two calls.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Screens(Vec<Display>);

impl Screens {
    /// Orders `displays` by their place on the desktop.
    #[must_use]
    pub(crate) fn new(mut displays: Vec<Display>) -> Self {
        displays.sort_by_key(|display| (display.x, display.y));
        Self(displays)
    }

    /// Each screen with its number.
    pub(crate) fn numbered(&self) -> impl Iterator<Item = (usize, &Display)> {
        self.0
            .iter()
            .enumerate()
            .map(|(index, display)| (index.saturating_add(1), display))
    }

    /// The screens `choice` names, with their numbers.
    ///
    /// # Errors
    ///
    /// [`ScreenError::None`] when the system reports no screen, and
    /// [`ScreenError::Unknown`] for a number past the last screen.
    pub(crate) fn chosen(&self, choice: Choice) -> Result<Vec<(usize, &Display)>, ScreenError> {
        if self.0.is_empty() {
            return Err(ScreenError::None);
        }
        match choice {
            Choice::All => Ok(self.numbered().collect()),
            Choice::Number(number) => {
                let wanted = usize::try_from(number.get()).unwrap_or(usize::MAX);
                self.numbered()
                    .find(|(index, _display)| *index == wanted)
                    .map(|found| vec![found])
                    .ok_or(ScreenError::Unknown {
                        number: number.get(),
                        count: self.0.len(),
                    })
            }
            Choice::Current => Ok(self
                .numbered()
                .find(|(_index, display)| display.active)
                .or_else(|| self.numbered().find(|(_index, display)| display.primary))
                .or_else(|| self.numbered().next())
                .into_iter()
                .collect()),
        }
    }

    /// The list `screen.list` gives the model, one line per screen.
    #[must_use]
    pub(crate) fn describe(&self) -> String {
        if self.0.is_empty() {
            return "No screen is connected.".to_owned();
        }
        let lines: Vec<String> = self
            .numbered()
            .map(|(number, display)| {
                let mut line = format!(
                    "Screen {number}: {}, {}x{} pixels at ({}, {})",
                    shown_name(&display.name),
                    display.width,
                    display.height,
                    display.x,
                    display.y
                );
                if display.primary {
                    line.push_str(", primary");
                }
                if display.active {
                    line.push_str(", holds the active window");
                }
                line.push('.');
                line
            })
            .collect();
        lines.join("\n")
    }
}

/// A monitor's name as the model reads it: printable characters only, at
/// most [`NAME_CHARS`], « unnamed » when nothing is left.
#[must_use]
pub(crate) fn shown_name(name: &str) -> String {
    let kept: String = name
        .chars()
        .filter(|character| !character.is_control())
        .take(NAME_CHARS)
        .collect();
    let kept = kept.trim();
    if kept.is_empty() {
        "unnamed".to_owned()
    } else {
        kept.to_owned()
    }
}

/// Which screens a look captures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Choice {
    /// The screen of the active window, or the primary screen.
    #[default]
    Current,
    /// One screen, by its number in `screen.list`.
    Number(NonZeroU32),
    /// Every screen.
    All,
}

/// The word the model writes for every screen.
pub(crate) const ALL: &str = "all";

impl TryFrom<Value> for Choice {
    type Error = ScreenError;

    fn try_from(value: Value) -> Result<Self, Self::Error> {
        match value {
            Value::String(word) if word == ALL => Ok(Self::All),
            Value::Number(number) => number
                .as_u64()
                .and_then(|number| u32::try_from(number).ok())
                .and_then(NonZeroU32::new)
                .map(Self::Number)
                .ok_or(ScreenError::Shape),
            _other => Err(ScreenError::Shape),
        }
    }
}

/// Why a screen cannot be chosen.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum ScreenError {
    /// The argument is neither a screen's number nor `"all"`.
    #[error("screen is a number from screen.list, or \"all\"")]
    Shape,
    /// A number past the last screen.
    #[error("there is no screen {number}: {count} screens are connected, see screen.list")]
    Unknown {
        /// The number asked for.
        number: u32,
        /// How many screens there are.
        count: usize,
    },
    /// The system reports no screen.
    #[error("no screen is connected")]
    None,
}

#[cfg(test)]
pub(crate) mod tests {
    use super::{Choice, Display, NAME_CHARS, NonZeroU32, ScreenError, Screens, Value, shown_name};

    /// Three screens as a desk holds them: the primary in the middle, a
    /// portrait one on its left, a smaller one on its right with the active
    /// window, given in the system's own order.
    pub(crate) fn desk() -> Vec<Display> {
        vec![
            Display {
                id: "DISPLAY1".to_owned(),
                name: "Middle".to_owned(),
                x: 0,
                y: 0,
                width: 64,
                height: 48,
                primary: true,
                active: false,
            },
            Display {
                id: "DISPLAY3".to_owned(),
                name: "Right".to_owned(),
                x: 64,
                y: 10,
                width: 40,
                height: 30,
                primary: false,
                active: true,
            },
            Display {
                id: "DISPLAY2".to_owned(),
                name: "Left".to_owned(),
                x: -48,
                y: 0,
                width: 48,
                height: 64,
                primary: false,
                active: false,
            },
        ]
    }

    fn names(chosen: &[(usize, &Display)]) -> Vec<(usize, String)> {
        chosen
            .iter()
            .map(|(number, display)| (*number, display.name.clone()))
            .collect()
    }

    #[test]
    fn screens_are_numbered_left_to_right() {
        let screens = Screens::new(desk());
        let numbered: Vec<(usize, &str)> = screens
            .numbered()
            .map(|(number, display)| (number, display.name.as_str()))
            .collect();
        assert_eq!(numbered, [(1, "Left"), (2, "Middle"), (3, "Right")]);
    }

    #[test]
    fn no_choice_is_the_screen_of_the_active_window() {
        let screens = Screens::new(desk());
        let chosen = screens.chosen(Choice::Current).expect("a screen");
        assert_eq!(names(&chosen), [(3, "Right".to_owned())]);
    }

    #[test]
    fn with_no_active_window_the_primary_screen_is_chosen() {
        let mut displays = desk();
        for display in &mut displays {
            display.active = false;
        }
        let screens = Screens::new(displays);
        let chosen = screens.chosen(Choice::Current).expect("a screen");
        assert_eq!(names(&chosen), [(2, "Middle".to_owned())]);
    }

    #[test]
    fn all_is_every_screen_in_order() {
        let screens = Screens::new(desk());
        let chosen = screens.chosen(Choice::All).expect("the screens");
        assert_eq!(
            names(&chosen),
            [
                (1, "Left".to_owned()),
                (2, "Middle".to_owned()),
                (3, "Right".to_owned())
            ]
        );
    }

    #[test]
    fn a_number_past_the_last_screen_is_refused() {
        let screens = Screens::new(desk());
        let number = NonZeroU32::new(4).expect("not zero");
        let err = screens.chosen(Choice::Number(number)).unwrap_err();
        assert_eq!(
            err,
            ScreenError::Unknown {
                number: 4,
                count: 3
            }
        );
    }

    #[test]
    fn no_screen_is_an_error_whatever_the_choice() {
        let screens = Screens::new(Vec::new());
        assert_eq!(screens.chosen(Choice::Current), Err(ScreenError::None));
        assert_eq!(screens.chosen(Choice::All), Err(ScreenError::None));
    }

    #[test]
    fn the_choice_is_a_positive_number_or_all() {
        assert_eq!(Choice::try_from(Value::from("all")), Ok(Choice::All));
        assert_eq!(
            Choice::try_from(Value::from(2)),
            Ok(Choice::Number(NonZeroU32::new(2).expect("not zero")))
        );
        for wrong in [
            Value::from(0),
            Value::from(-1),
            Value::from(1.5),
            Value::from("2"),
            Value::from("All"),
            Value::Null,
        ] {
            assert_eq!(Choice::try_from(wrong), Err(ScreenError::Shape));
        }
    }

    #[test]
    fn the_list_gives_each_screen_its_number_size_and_place() {
        let list = Screens::new(desk()).describe();
        assert_eq!(
            list,
            "Screen 1: Left, 48x64 pixels at (-48, 0).\n\
             Screen 2: Middle, 64x48 pixels at (0, 0), primary.\n\
             Screen 3: Right, 40x30 pixels at (64, 10), holds the active window."
        );
    }

    #[test]
    fn a_name_keeps_printable_characters_and_a_bounded_length() {
        assert_eq!(shown_name("DELL\nU2419H\u{7}"), "DELLU2419H");
        assert_eq!(shown_name(" \t"), "unnamed");
        assert_eq!(shown_name(&"x".repeat(100)).chars().count(), NAME_CHARS);
    }
}
