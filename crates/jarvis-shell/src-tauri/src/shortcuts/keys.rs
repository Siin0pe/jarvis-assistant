//! Reading the keys of a shortcut, as the settings hold them.

use std::str::FromStr;

use tauri_plugin_global_shortcut::{Code, Modifiers};

pub(crate) use tauri_plugin_global_shortcut::Shortcut as Keys;

/// The keys written in `text` (`Control+Shift+KeyP`, `Alt+F5`), in the
/// syntax of `global-hotkey`, the library under the plugin. `None` when the
/// text cannot be read, or when the keys type text, which a global shortcut
/// would take from every application: a key alone or with Shift alone, and
/// Ctrl+Alt on a character key, which Windows reads as AltGr (AltGr+0 types
/// `@` and AltGr+E `€` on a French keyboard).
pub(super) fn parse(text: &str) -> Option<Keys> {
    let keys = Keys::from_str(text.trim()).ok()?;
    let mods = keys.mods & (Modifiers::CONTROL | Modifiers::ALT | Modifiers::SUPER);
    let alt_gr = mods == Modifiers::CONTROL | Modifiers::ALT && types_a_character(keys.key);
    (!mods.is_empty() && !alt_gr).then_some(keys)
}

/// Letters, digits and punctuation: the keys AltGr gives characters to.
fn types_a_character(key: Code) -> bool {
    use Code::{
        Backquote, Backslash, BracketLeft, BracketRight, Comma, Equal, IntlBackslash, Minus,
        Period, Quote, Semicolon, Slash,
    };
    let name = key.to_string();
    (name.len() == 4 && name.starts_with("Key"))
        || (name.len() == 6 && name.starts_with("Digit"))
        || matches!(
            key,
            Backquote
                | Backslash
                | BracketLeft
                | BracketRight
                | Comma
                | Equal
                | IntlBackslash
                | Minus
                | Period
                | Quote
                | Semicolon
                | Slash
        )
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{ShortcutAction, Shortcuts};

    use super::{Code, Keys, Modifiers, parse};

    #[test]
    fn the_default_keys_are_the_spec_keys() {
        let expected = [
            Keys::new(Some(Modifiers::CONTROL), Code::Space),
            Keys::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyP),
            Keys::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyS),
        ];
        let defaults = Shortcuts::default();
        for (action, expected) in ShortcutAction::ALL.into_iter().zip(expected) {
            assert_eq!(parse(defaults.keys(action)), Some(expected));
        }
    }

    #[test]
    fn other_spellings_of_the_same_keys_are_read() {
        let expected = Some(Keys::new(
            Some(Modifiers::CONTROL | Modifiers::SHIFT),
            Code::KeyJ,
        ));
        assert_eq!(parse("Ctrl+Shift+J"), expected);
        assert_eq!(parse(" control + shift + KeyJ "), expected);
        // Ctrl+Alt on a key that types nothing is no AltGr character.
        assert_eq!(
            parse("Control+Alt+Space"),
            Some(Keys::new(
                Some(Modifiers::CONTROL | Modifiers::ALT),
                Code::Space
            ))
        );
        assert_eq!(
            parse("Super+F5"),
            Some(Keys::new(Some(Modifiers::SUPER), Code::F5))
        );
    }

    #[test]
    fn unreadable_keys_or_keys_without_a_modifier_are_refused() {
        for text in [
            "",
            "Control+",
            "Control+Banana",
            "Control+KeyA+KeyB",
            // Taken from every text typed.
            "KeyA",
            "Shift+KeyA",
            "Space",
            // AltGr on Windows: `@`, `€`, `]` on a French keyboard.
            "Control+Alt+Digit0",
            "Ctrl+Alt+E",
            "Control+Alt+Minus",
        ] {
            assert_eq!(parse(text), None, "{text}");
        }
    }
}
