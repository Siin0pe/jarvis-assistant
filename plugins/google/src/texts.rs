//! The crate's Fluent catalogues (`texts/<lang>.ftl`, ADR-0248), built into
//! the program: the cards of Google's changes.

use std::sync::LazyLock;

use jarvis_protocol::{Catalogues, Lang, MessageArgs};

/// The catalogue of `lang`.
pub(crate) const fn source(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => include_str!("../texts/fr.ftl"),
        Lang::En => include_str!("../texts/en.ftl"),
    }
}

/// `None` when a catalogue cannot be read, which the tests refuse.
static CATALOGUES: LazyLock<Option<Catalogues>> = LazyLock::new(|| {
    Catalogues::parse(Lang::ALL.map(|lang| (lang, source(lang))))
        .inspect_err(|error| tracing::error!(%error, "cannot read the plugin's catalogues"))
        .ok()
});

/// The message `id` in `lang`; its id when the catalogues cannot give it,
/// which the tests refuse.
pub(crate) fn say(lang: Lang, id: &'static str, args: &MessageArgs<'_>) -> String {
    let Some(catalogues) = CATALOGUES.as_ref() else {
        // A copy, only when the catalogues fail: the id is a constant.
        return id.to_owned();
    };
    catalogues.format(lang, id, args).unwrap_or_else(|error| {
        tracing::error!(%error, id, "cannot format a message of the plugin");
        id.to_owned()
    })
}
