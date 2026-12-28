//! Shows a start failure to the user where nobody reads stderr.
//!
//! A release build on Windows has no console (`windows_subsystem =
//! "windows"`): an error returned by `main` would go nowhere, and an error
//! before the logs exist would leave no trace at all. There, the error is
//! shown in a native message box. Elsewhere, `main` prints it to stderr.

#[cfg(unix)]
#[path = "start_failure/unix.rs"]
mod system;
#[cfg(windows)]
#[path = "start_failure/windows.rs"]
mod system;
#[cfg(test)]
#[path = "start_failure/tests.rs"]
mod tests;

use jarvis_protocol::{CatalogueError, Catalogues, Lang, MessageArgs};
use jarvis_storage::{Config, DataDir, StorageError};

pub use system::show_start_failure;

/// The language of the start failure's box: the one `config.toml` records
/// when it can be read, else the system's.
#[must_use]
pub fn language() -> Lang {
    language_from(DataDir::resolve(), system_locale().unwrap_or(Lang::En))
}

/// The language the system's locale names; `None` when it names none, as
/// for a macOS app started from the Finder.
pub(crate) fn system_locale() -> Option<Lang> {
    system::system_locale()
}

/// The language of a start whose data folder is `data`: the one
/// `config.toml` records when it can be read, else `system`.
fn language_from(data: Result<DataDir, StorageError>, system: Lang) -> Lang {
    data.map_or(system, |data| {
        let file = data.config_file();
        if file.is_file() {
            Config::load(&file).map_or(system, |config| config.settings.language)
        } else {
            system
        }
    })
}

/// The language of a locale, in POSIX form (`fr_FR.UTF-8`) or as a language
/// tag (`fr-FR`): French for a French one, English otherwise, the fallback.
fn locale_language(locale: &str) -> Lang {
    let language = locale.split(['.', '@', '_', '-']).next().unwrap_or("");
    if language.eq_ignore_ascii_case("fr") {
        Lang::Fr
    } else {
        Lang::En
    }
}

/// The message box's title.
///
/// # Errors
///
/// [`CatalogueError`] when the message is missing or cannot be formatted.
pub fn title(catalogues: &Catalogues, lang: Lang) -> Result<String, CatalogueError> {
    catalogues.format(lang, "start-failure-title", &MessageArgs::new())
}

/// What the box says: what the user can do, then the error itself.
///
/// The log has the message alone, which names a TOML file's line and column
/// but never its text; the box, which the user alone reads, also
/// gets the whole `toml` error so they can fix the faulty line.
///
/// # Errors
///
/// [`CatalogueError`] when a message is missing or cannot be formatted.
pub fn message(
    catalogues: &Catalogues,
    lang: Lang,
    error: &anyhow::Error,
) -> Result<String, CatalogueError> {
    let toml = error
        .downcast_ref::<StorageError>()
        .and_then(StorageError::toml_details);
    let advice_id = if toml.is_some() {
        "start-failure-fix-toml"
    } else {
        "start-failure-restart"
    };
    let advice = catalogues.format(lang, advice_id, &MessageArgs::new())?;
    let detail = catalogues.format(lang, "start-failure-detail", &MessageArgs::new())?;
    let mut message = format!("{advice}\n\n{detail}\n{error:#}");
    if let Some(details) = toml {
        message.push_str("\n\n");
        message.push_str(&details.to_string());
    }
    Ok(message)
}
