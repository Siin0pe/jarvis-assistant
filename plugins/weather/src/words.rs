//! The plugin's words in each of Jarvis's languages, from its catalogues
//! (`texts/<lang>.ftl`, ADR-0175).

use jarvis_protocol::{Catalogues, Lang, Localized, MessageArgs};

/// The catalogue of `lang`, built into the program.
const fn source(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => include_str!("../texts/fr.ftl"),
        Lang::En => include_str!("../texts/en.ftl"),
    }
}

/// That no place has the city's name. A message the catalogues lack is its
/// id, which the test refuses.
pub(crate) fn unknown_city() -> Localized {
    let catalogues = Catalogues::parse(Lang::ALL.map(|lang| (lang, source(lang)))).ok();
    let say = |lang| {
        catalogues
            .as_ref()
            .and_then(|all| all.format(lang, "unknown-city", &MessageArgs::new()).ok())
            .unwrap_or_else(|| "unknown-city".to_owned())
    };
    Lang::ALL
        .into_iter()
        .fold(Localized::new(say(Lang::En)), |texts, lang| {
            texts.with(lang, say(lang))
        })
}

#[cfg(test)]
mod tests {
    use super::{Lang, unknown_city};

    #[test]
    fn every_language_has_its_words() {
        let words = unknown_city();
        for lang in Lang::ALL {
            assert_ne!(words.get(lang), "unknown-city");
        }
    }
}
