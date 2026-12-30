//! The plugin's words in each of Jarvis's languages, from its catalogues
//! (`texts/<lang>.ftl`, ADR-0175).

use std::sync::LazyLock;

use jarvis_protocol::{Catalogues, Lang, Localized, MessageArgs};

/// The bound of a plugin notice's text, in characters (`PluginNotice::text`).
const NOTICE_CHARS: usize = 300;

/// The catalogue of `lang`, built into the program.
const fn source(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => include_str!("../texts/fr.ftl"),
        Lang::En => include_str!("../texts/en.ftl"),
    }
}

static CATALOGUES: LazyLock<Option<Catalogues>> =
    LazyLock::new(|| Catalogues::parse(Lang::ALL.map(|lang| (lang, source(lang)))).ok());

/// The message `id` in `lang`; its id if the catalogues lack it, which the
/// test refuses.
fn say(lang: Lang, id: &str, args: &MessageArgs<'_>) -> String {
    CATALOGUES
        .as_ref()
        .and_then(|all| all.format(lang, id, args).ok())
        .unwrap_or_else(|| id.to_owned())
}

/// The message `id` in each language, English required.
fn localized(id: &str, args: &MessageArgs<'_>) -> Localized {
    Lang::ALL
        .into_iter()
        .fold(Localized::new(say(Lang::En, id, args)), |texts, lang| {
            texts.with(lang, say(lang, id, args))
        })
}

/// That no place has the city's name.
pub(crate) fn unknown_city() -> Localized {
    localized("unknown-city", &MessageArgs::new())
}

/// That several places have the city's name, naming as many as fit in one
/// notice.
pub(crate) fn several_cities(places: &[String]) -> Localized {
    for count in (0..=places.len()).rev() {
        let list = places[..count].join("; ");
        let args = MessageArgs::new().text("places", &list);
        let texts = localized("several-cities", &args);
        if texts
            .values()
            .all(|text| text.chars().count() <= NOTICE_CHARS)
        {
            return texts;
        }
    }
    localized("several-cities", &MessageArgs::new().text("places", ""))
}

#[cfg(test)]
mod tests {
    use super::{Lang, NOTICE_CHARS, several_cities, unknown_city};

    #[test]
    fn every_language_has_its_words() {
        let words = unknown_city();
        for lang in Lang::ALL {
            assert_ne!(words.get(lang), "unknown-city");
        }
        let places = [
            "Saint-Denis, La Réunion, France".to_owned(),
            "Saint-Denis, Île-de-France, France".to_owned(),
        ];
        let words = several_cities(&places);
        for lang in Lang::ALL {
            let text = words.get(lang);
            assert_ne!(text, "several-cities");
            assert!(text.contains(places[0].as_str()), "{text}");
            assert!(text.contains(places[1].as_str()), "{text}");
        }
    }

    #[test]
    fn a_notice_stays_within_its_text_bound() {
        let places = vec!["x".repeat(400); 5];
        let words = several_cities(&places);
        for lang in Lang::ALL {
            assert!(words.get(lang).chars().count() <= NOTICE_CHARS);
        }
    }
}
