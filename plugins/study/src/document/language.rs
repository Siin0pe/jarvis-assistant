//! The language a document's own words are written in: the labels the plugin
//! adds around what the model wrote, from its catalogues (`texts/<lang>.ftl`,
//! ADR-0175).

use std::sync::LazyLock;

use jarvis_protocol::{Catalogues, Lang, MessageArgs};

/// The language of a document no one named one for.
pub(crate) const DEFAULT_LANGUAGE: Lang = Lang::Fr;

/// The plugin's catalogues, built into its program.
static CATALOGUES: LazyLock<Option<Catalogues>> =
    LazyLock::new(|| Catalogues::parse(Lang::ALL.map(|lang| (lang, source(lang)))).ok());

const fn source(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => include_str!("../../texts/fr.ftl"),
        Lang::En => include_str!("../../texts/en.ftl"),
    }
}

/// The words the plugin writes around the model's content.
#[derive(Debug)]
pub(crate) struct Labels {
    /// Above a revision sheet's title.
    pub(crate) sheet: String,
    /// The key points' box.
    pub(crate) key_points: String,
    /// The pitfalls' box.
    pub(crate) pitfalls: String,
    /// The summary's box.
    pub(crate) summary: String,
    /// Above the exercises' title.
    pub(crate) exercises: String,
    /// Above the correction's title.
    pub(crate) correction: String,
    /// Before an exercise's number.
    pub(crate) exercise: String,
    /// The three levels, the easiest first.
    pub(crate) levels: [String; 3],
    /// Before the pages a part comes from.
    pub(crate) source: String,
}

impl Labels {
    /// The labels of `lang`; a message id stands for one the catalogues lack,
    /// which the tests refuse.
    pub(crate) fn new(lang: Lang) -> Self {
        let word = |id: &str| {
            CATALOGUES
                .as_ref()
                .and_then(|catalogues| catalogues.format(lang, id, &MessageArgs::new()).ok())
                .unwrap_or_else(|| id.to_owned())
        };
        Self {
            sheet: word("document-sheet"),
            key_points: word("document-key-points"),
            pitfalls: word("document-pitfalls"),
            summary: word("document-summary"),
            exercises: word("document-exercises"),
            correction: word("document-correction"),
            exercise: word("document-exercise"),
            levels: [
                word("document-level-easy"),
                word("document-level-medium"),
                word("document-level-hard"),
            ],
            source: word("document-source"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_names_every_label() {
        for lang in Lang::ALL {
            let labels = Labels::new(lang);
            let words = [
                &labels.sheet,
                &labels.key_points,
                &labels.pitfalls,
                &labels.summary,
                &labels.exercises,
                &labels.correction,
                &labels.exercise,
                &labels.levels[0],
                &labels.levels[1],
                &labels.levels[2],
                &labels.source,
            ];
            for word in words {
                assert!(!word.starts_with("document-"), "{lang:?} {word}");
            }
        }
        assert_eq!(Labels::new(Lang::En).source, "Source: ");
        assert_eq!(Labels::new(Lang::Fr).source, "Source : ");
    }
}
