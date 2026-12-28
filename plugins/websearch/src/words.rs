//! The words a browser fallback link shows, in each of Jarvis's languages.

use jarvis_protocol::Lang;

/// The title and description of the browser fallback link for `query`, in
/// `lang`.
pub(crate) fn browser_link(lang: Lang, query: &str) -> (String, &'static str) {
    match lang {
        Lang::Fr => (
            format!("Rechercher « {query} » sur le web"),
            "Ouvrir cette recherche dans le navigateur",
        ),
        Lang::En => (
            format!("Search the web for \"{query}\""),
            "Open this search in the browser",
        ),
    }
}
