//! Windows: a release build has no console, so the error goes to a native
//! message box; a debug build has one, and `main` prints it there.

use jarvis_protocol::Lang;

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

/// The language Windows shows its own interface in.
pub(super) fn system_language() -> Lang {
    sys_locale::get_locale().map_or(Lang::En, |locale| super::locale_language(&locale))
}
