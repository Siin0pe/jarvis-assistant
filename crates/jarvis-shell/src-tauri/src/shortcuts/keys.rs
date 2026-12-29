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
    use jarvis_protocol::{PluginManifest, ShortcutAction, Shortcuts};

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

    /// The manifest validates a plugin's keys on its own (`jarvis-protocol`
    /// cannot depend on the shell): over everything its grammar writes, it
    /// accepts exactly what the shell reads.
    #[test]
    fn the_manifest_accepts_exactly_the_keys_the_shell_reads() {
        let keys: Vec<String> = ('A'..='Z')
            .chain('0'..='9')
            .map(String::from)
            .chain((1..=24).map(|n| format!("F{n}")))
            .chain(["Space".to_owned(), "F01".to_owned(), "F25".to_owned()])
            .collect();
        let modifiers: [&str; 5] = ["Ctrl", "Alt", "Shift", "Super", "Win"];
        for chosen in 0..1_u32 << modifiers.len() {
            let prefix: String = modifiers
                .iter()
                .enumerate()
                .filter(|(bit, _)| chosen & (1 << bit) != 0)
                .map(|(_, modifier)| [*modifier, "+"].concat())
                .collect();
            for key in &keys {
                let text = format!("{prefix}{key}");
                let manifest = PluginManifest::from_toml(&format!(
                    "[plugin]\nid = \"jarvis.x\"\nname = \"X\"\ndescription = \"D\"\nversion = \"0.1.0\"\napi = \"1\"\n[interface]\nshortcuts = [{{ id = \"s\", label = \"L\", keys = \"{text}\", action = {{ prompt = \"p\" }} }}]\n"
                ));
                assert_eq!(manifest.is_ok(), parse(&text).is_some(), "{text}");
            }
        }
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
