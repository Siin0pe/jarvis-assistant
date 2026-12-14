//! The language a document's own words are written in: the labels the plugin
//! adds around what the model wrote.

use serde::Deserialize;

/// The language of a document's labels, French unless the model asks for
/// English.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Language {
    /// French.
    #[default]
    Fr,
    /// English.
    En,
}

/// The words the plugin writes around the model's content.
#[derive(Debug)]
pub(crate) struct Labels {
    /// Above a revision sheet's title.
    pub(crate) sheet: &'static str,
    /// The key points' box.
    pub(crate) key_points: &'static str,
    /// The pitfalls' box.
    pub(crate) pitfalls: &'static str,
    /// The summary's box.
    pub(crate) summary: &'static str,
    /// Above the exercises' title.
    pub(crate) exercises: &'static str,
    /// Above the correction's title.
    pub(crate) correction: &'static str,
    /// Before an exercise's number.
    pub(crate) exercise: &'static str,
    /// The three levels, the easiest first.
    pub(crate) levels: [&'static str; 3],
    /// Before the pages a part comes from.
    pub(crate) source: &'static str,
}

const FRENCH: Labels = Labels {
    sheet: "Fiche de révision",
    key_points: "À retenir",
    pitfalls: "Pièges à éviter",
    summary: "En résumé",
    exercises: "Exercices",
    correction: "Corrigé",
    exercise: "Exercice",
    levels: ["Facile", "Intermédiaire", "Difficile"],
    source: "Source : ",
};

const ENGLISH: Labels = Labels {
    sheet: "Revision sheet",
    key_points: "Key points",
    pitfalls: "Pitfalls",
    summary: "Summary",
    exercises: "Exercises",
    correction: "Answers",
    exercise: "Exercise",
    levels: ["Easy", "Intermediate", "Hard"],
    source: "Source: ",
};

impl Language {
    /// The language's labels.
    pub(crate) const fn labels(self) -> &'static Labels {
        match self {
            Self::Fr => &FRENCH,
            Self::En => &ENGLISH,
        }
    }

    /// The language's code, for the HTML `lang` attribute.
    pub(crate) const fn code(self) -> &'static str {
        match self {
            Self::Fr => "fr",
            Self::En => "en",
        }
    }
}
