//! The words a browser fallback link shows, from the plugin's catalogues
//! (`texts/<lang>.ftl`, ADR-0248).

use std::sync::LazyLock;

use jarvis_protocol::{Catalogues, Lang, MessageArgs};

/// The plugin's catalogues, built into its program.
static CATALOGUES: LazyLock<Option<Catalogues>> =
    LazyLock::new(|| Catalogues::parse(Lang::ALL.map(|lang| (lang, source(lang)))).ok());

/// The catalogue of `lang`, built into the program.
const fn source(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => include_str!("../texts/fr.ftl"),
        Lang::En => include_str!("../texts/en.ftl"),
    }
}

/// The message `id` in `lang`; its id if the catalogues lack it, which the
/// tests of the link refuse.
fn message(lang: Lang, id: &str, args: &MessageArgs<'_>) -> String {
    CATALOGUES
        .as_ref()
        .and_then(|catalogues| catalogues.format(lang, id, args).ok())
        .unwrap_or_else(|| id.to_owned())
}

/// The title and description of the browser fallback link for `query`, in
/// `lang`.
pub(crate) fn browser_link(lang: Lang, query: &str) -> (String, String) {
    let args = MessageArgs::new().text("query", query);
    (
        message(lang, "browser-title", &args),
        message(lang, "browser-description", &MessageArgs::new()),
    )
}
