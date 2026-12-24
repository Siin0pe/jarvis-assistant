//! The words for a folder deleted with its content (ADR-0130), written once:
//! the end of the step's sentence, and the step's name, which Jarvis says
//! alone when the sentence is too long to be heard.

use jarvis_protocol::{Lang, ToolLabel};

/// What the step's sentence ends with: « Supprimer Vacances et tout ce qu'il
/// contient ».
pub(super) const fn suffix(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => " et tout ce qu'il contient",
        Lang::En => " and everything in it",
    }
}

/// The step's name, in place of the tool's label: that one does not say that
/// the content goes too.
pub(super) fn label() -> ToolLabel {
    ToolLabel {
        en: name(Lang::En, 1),
        fr: name(Lang::Fr, 1),
    }
}

/// `folders` such steps, by one name.
pub(super) fn name(lang: Lang, folders: usize) -> String {
    match (lang, folders) {
        (Lang::Fr, 1) => format!("Supprimer un dossier{}", suffix(lang)),
        (Lang::En, 1) => format!("Delete a folder{}", suffix(lang)),
        (Lang::Fr, _) => format!("Supprimer {folders} dossiers et tout ce qu'ils contiennent"),
        (Lang::En, _) => format!("Delete {folders} folders and everything in them"),
    }
}
