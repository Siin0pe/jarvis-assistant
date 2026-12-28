//! Windows: a release build has no console, so the error goes to a native
//! message box; a debug build has one, and `main` prints it there.

use jarvis_protocol::Lang;
use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;

/// Shows `error`, the reason Jarvis could not start, in a native message
/// box on a release build for Windows; does nothing elsewhere, where `main`
/// prints it to stderr. Blocks until the user closes the box.
#[cfg(not(debug_assertions))]
pub fn show_start_failure(error: &anyhow::Error) {
    let lang = super::language();
    let rendered = crate::i18n::catalogues().ok().and_then(|catalogues| {
        let title = super::title(&catalogues, lang).ok()?;
        let message = super::message(&catalogues, lang, error).ok()?;
        Some((title, message))
    });
    let Some((title, message)) = rendered else {
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("Jarvis")
            .set_description(format!("{error:#}"))
            .show();
        return;
    };
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title(title)
        .set_description(message)
        .show();
}

/// Does nothing in a debug build, which has a console: `main` prints the
/// error to stderr.
#[cfg(debug_assertions)]
pub fn show_start_failure(_error: &anyhow::Error) {}

/// The language Windows shows its own interface in: French for a French UI
/// language, English otherwise, the fallback.
#[expect(
    unsafe_code,
    reason = "GetUserDefaultUILanguage reads the user's UI language; the call takes no pointer"
)]
pub fn system_language() -> Lang {
    // SAFETY: GetUserDefaultUILanguage returns a `LANGID` and reads no memory of the caller.
    let langid = unsafe { GetUserDefaultUILanguage() };
    language_of_langid(langid)
}

/// The language of a Windows language id: French for its primary language
/// (`LANG_FRENCH`, `0x0C`), English otherwise.
fn language_of_langid(langid: u16) -> Lang {
    const PRIMARY_LANGUAGE_MASK: u16 = 0x03ff;
    const LANG_FRENCH: u16 = 0x0c;
    if (langid & PRIMARY_LANGUAGE_MASK) == LANG_FRENCH {
        Lang::Fr
    } else {
        Lang::En
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_french_ui_language_asks_for_french_and_any_other_for_english() {
        assert_eq!(language_of_langid(0x040c), Lang::Fr);
        assert_eq!(language_of_langid(0x0c0c), Lang::Fr);
        assert_eq!(language_of_langid(0x0409), Lang::En);
        assert_eq!(language_of_langid(0x0407), Lang::En);
    }
}
