//! The nature of each setting's value and the labels of its values, so the
//! model's error, `settings.get`, the card and the notice all read from the
//! settings table.

use jarvis_protocol::Lang;

use crate::messages;

/// A label of a value in the reader's language.
#[derive(Debug, Clone, Copy)]
pub(super) enum Label {
    /// The same in both languages.
    Fixed(&'static str),
    /// From the catalogues.
    Text(fn(Lang) -> String),
}

impl Label {
    pub(super) fn in_lang(self, lang: Lang) -> String {
        match self {
            Self::Fixed(text) => text.to_owned(),
            Self::Text(label) => label(lang),
        }
    }
}

/// A value of a closed list: its wire name and its label.
#[derive(Debug, Clone, Copy)]
pub(super) struct Choice {
    pub(super) wire: &'static str,
    pub(super) label: Label,
}

/// One of a closed list of values, with every value and its label.
#[derive(Debug, Clone, Copy)]
pub(super) struct Closed {
    pub(super) choices: &'static [Choice],
}

impl Closed {
    /// The list of allowed values, as the model reads it.
    fn takes(self) -> String {
        let names: Vec<String> = self
            .choices
            .iter()
            .map(|choice| format!("\"{}\"", choice.wire))
            .collect();
        match names.split_last() {
            Some((last, [])) => last.clone(),
            Some((last, rest)) => format!("{} or {last}", rest.join(", ")),
            None => String::new(),
        }
    }

    /// Whether `value` is the wire name of one of the list. Deserializing
    /// alone also reads `{"beta": null}` as a variant.
    pub(super) fn lists(self, value: &serde_json::Value) -> bool {
        value
            .as_str()
            .is_some_and(|wire| self.choices.iter().any(|choice| choice.wire == wire))
    }

    /// The label of `value`, or the value as written when it is not one of
    /// the list.
    pub(super) fn label(self, lang: Lang, value: &serde_json::Value) -> String {
        let Some(wire) = value.as_str() else {
            return value.to_string();
        };
        self.choices
            .iter()
            .find(|choice| choice.wire == wire)
            .map_or_else(|| wire.to_owned(), |choice| choice.label.in_lang(lang))
    }
}

/// The nature of a setting's value and how its values read in words.
#[derive(Debug, Clone, Copy)]
pub(super) enum ValueKind {
    /// A yes/no switch.
    Switch,
    /// A delay in milliseconds, shown and spoken in seconds.
    Delay,
    /// One of a closed list of values.
    Closed(Closed),
    /// A voice id, or null for the default.
    Voice,
    /// A microphone id, or null for the system's.
    Microphone,
    /// A model profile name; known ones have a label of their own.
    Profile,
    /// The keys of a global shortcut.
    Keys,
    /// Quiet hours, or null for none.
    QuietHours,
}

impl ValueKind {
    /// What the model reads of a value of this kind.
    pub(super) fn takes(self) -> String {
        match self {
            Self::Switch => "true or false".to_owned(),
            Self::Delay => "a number of milliseconds".to_owned(),
            Self::Closed(closed) => closed.takes(),
            Self::Voice => "a voice id, or null for the default".to_owned(),
            Self::Microphone => "a microphone id, or null for the system's".to_owned(),
            Self::Profile => "a model profile name".to_owned(),
            Self::Keys => "keys such as \"Control+Shift+KeyP\"".to_owned(),
            Self::QuietHours => "{\"startMin\":0-1439,\"endMin\":0-1439} or null".to_owned(),
        }
    }
}

pub(super) const LANGUAGE: Closed = Closed {
    choices: &[
        Choice {
            wire: "fr",
            label: Label::Text(|lang| messages::value_language(lang, "fr")),
        },
        Choice {
            wire: "en",
            label: Label::Text(|lang| messages::value_language(lang, "en")),
        },
    ],
};

pub(super) const APPEARANCE: Closed = Closed {
    choices: &[
        Choice {
            wire: "dark",
            label: Label::Text(messages::value_dark),
        },
        Choice {
            wire: "light",
            label: Label::Text(messages::value_light_theme),
        },
    ],
};

pub(super) const RECOGNITION_MODEL: Closed = Closed {
    choices: &[
        Choice {
            wire: "light",
            label: Label::Text(messages::value_light_model),
        },
        Choice {
            wire: "medium",
            label: Label::Text(messages::value_medium),
        },
        Choice {
            wire: "heavy",
            label: Label::Text(messages::value_heavy),
        },
    ],
};

pub(super) const SCREEN_READING: Closed = Closed {
    choices: &[
        Choice {
            wire: "fast",
            label: Label::Text(messages::value_fast),
        },
        Choice {
            wire: "precise",
            label: Label::Text(messages::value_precise),
        },
    ],
};

pub(super) const CONTEXT_SIZE: Closed = Closed {
    choices: &[
        Choice {
            wire: "automatic",
            label: Label::Text(messages::value_automatic),
        },
        Choice {
            wire: "32k",
            label: Label::Fixed("32k"),
        },
        Choice {
            wire: "128k",
            label: Label::Fixed("128k"),
        },
        Choice {
            wire: "256k",
            label: Label::Fixed("256k"),
        },
    ],
};

pub(super) const GRAPHICS: Closed = Closed {
    choices: &[
        Choice {
            wire: "automatic",
            label: Label::Text(messages::value_automatic),
        },
        Choice {
            wire: "cuda",
            label: Label::Fixed("CUDA"),
        },
        Choice {
            wire: "vulkan",
            label: Label::Fixed("Vulkan"),
        },
        Choice {
            wire: "processor",
            label: Label::Text(messages::value_processor),
        },
    ],
};

pub(super) const FUNCTION_BAR: Closed = Closed {
    choices: &[
        Choice {
            wire: "left",
            label: Label::Text(messages::value_left),
        },
        Choice {
            wire: "top",
            label: Label::Text(messages::value_top),
        },
        Choice {
            wire: "right",
            label: Label::Text(messages::value_right),
        },
    ],
};

pub(super) const DISPLAY_MODES: Closed = Closed {
    choices: &[
        Choice {
            wire: "fullscreen",
            label: Label::Text(messages::value_full_screen),
        },
        Choice {
            wire: "borderless",
            label: Label::Text(messages::value_borderless),
        },
        Choice {
            wire: "windowed",
            label: Label::Text(messages::value_windowed),
        },
    ],
};

pub(super) const UPDATE_CHANNEL: Closed = Closed {
    choices: &[
        Choice {
            wire: "live",
            label: Label::Text(messages::value_stable),
        },
        Choice {
            wire: "beta",
            label: Label::Text(messages::value_beta),
        },
    ],
};

pub(super) const PROFILE_NAMES: &[Choice] = &[
    Choice {
        wire: "light",
        label: Label::Text(messages::value_light_model),
    },
    Choice {
        wire: "standard",
        label: Label::Text(messages::value_standard),
    },
];

#[cfg(test)]
mod tests {
    use jarvis_protocol::{
        Appearance, ContextSize, DisplayMode, FunctionBar, GraphicsChoice, RecognitionModel,
        ScreenReading, UpdateChannel,
    };

    use super::super::SETTINGS;
    use super::{
        APPEARANCE, CONTEXT_SIZE, Closed, DISPLAY_MODES, FUNCTION_BAR, GRAPHICS, LANGUAGE, Lang,
        RECOGNITION_MODEL, SCREEN_READING, UPDATE_CHANNEL, ValueKind,
    };

    fn wires<T: serde::Serialize>(all: &[T]) -> Vec<String> {
        all.iter()
            .map(|value| {
                serde_json::to_value(value)
                    .ok()
                    .and_then(|value| value.as_str().map(str::to_owned))
                    .expect("a variant is written as a string")
            })
            .collect()
    }

    /// Every closed list, with what its protocol type writes.
    fn closed_lists() -> [(Closed, Vec<String>); 9] {
        [
            (LANGUAGE, wires(&Lang::ALL)),
            (APPEARANCE, wires(&Appearance::ALL)),
            (RECOGNITION_MODEL, wires(&RecognitionModel::ALL)),
            (SCREEN_READING, wires(&ScreenReading::ALL)),
            (CONTEXT_SIZE, wires(&ContextSize::ALL)),
            (GRAPHICS, wires(&GraphicsChoice::ALL)),
            (FUNCTION_BAR, wires(&FunctionBar::ALL)),
            (DISPLAY_MODES, wires(&DisplayMode::ALL)),
            (UPDATE_CHANNEL, wires(&UpdateChannel::ALL)),
        ]
    }

    fn listed(closed: Closed) -> Vec<String> {
        closed
            .choices
            .iter()
            .map(|choice| choice.wire.to_owned())
            .collect()
    }

    /// A variant added to a protocol type must reach the setting's list, and
    /// the list cannot name a value the type does not write.
    #[test]
    fn every_closed_list_is_the_variants_of_its_type() {
        for (closed, variants) in closed_lists() {
            assert_eq!(listed(closed), variants);
        }
    }

    #[test]
    fn every_closed_setting_has_its_list_checked() {
        for setting in SETTINGS {
            if let ValueKind::Closed(closed) = setting.value {
                assert!(
                    closed_lists()
                        .iter()
                        .any(|(_, variants)| *variants == listed(closed)),
                    "{} has a list no type is compared with",
                    setting.key
                );
            }
        }
    }

    #[test]
    fn every_closed_value_has_a_label_in_both_languages() {
        for (closed, _) in closed_lists() {
            assert!(!closed.choices.is_empty());
            for choice in closed.choices {
                for lang in Lang::ALL {
                    assert!(
                        !choice.label.in_lang(lang).is_empty(),
                        "no label for {} in {lang:?}",
                        choice.wire
                    );
                }
            }
        }
    }
}
