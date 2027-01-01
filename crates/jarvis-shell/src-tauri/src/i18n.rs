//! The shell's Fluent catalogues (ADR-0248): the tray menu and tooltip, the
//! shell's notices and the start failure window read `texts/<lang>.ftl`.

use jarvis_protocol::{CatalogueError, Catalogues, Lang};

/// Parses the shell's built-in catalogues, one per language of `Lang`.
///
/// # Errors
///
/// [`CatalogueError`] when a catalogue is not valid Fluent or English is
/// missing.
pub(crate) fn catalogues() -> Result<Catalogues, CatalogueError> {
    Catalogues::parse(Lang::ALL.map(|lang| (lang, source(lang))))
}

/// The catalogue of `lang`, built into the program.
const fn source(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => include_str!("../texts/fr.ftl"),
        Lang::En => include_str!("../texts/en.ftl"),
    }
}

#[cfg(test)]
mod tests {
    use super::{Lang, catalogues};

    #[test]
    fn the_shell_catalogues_load_every_language() {
        let catalogues = catalogues().unwrap();
        let languages: Vec<Lang> = catalogues.languages().collect();
        assert_eq!(languages, Lang::ALL);
    }
}
