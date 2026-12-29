//! Localized messages read from Fluent catalogues (ADR-0175).
//!
//! One catalogue holds the messages of one component in one language, in
//! Project Fluent's format (`texts/<lang>.ftl` in the component's folder).
//! Every catalogue set has English, the fallback when a language lacks a
//! message or its formatting fails. A plugin's catalogue is untrusted input:
//! [`CatalogueSource`] bounds its size and [`Catalogue::parse`] refuses
//! invalid Fluent and repeated ids.

use std::collections::BTreeMap;
use std::fmt;

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentError, FluentResource};
use unic_langid::LanguageIdentifier;

use crate::ids::PluginId;
use crate::voice::Lang;

/// The longest catalogue accepted for one language of one component, in
/// bytes: 32 KiB, the bound of the revision sheet (`docs/rules/numbers.md`).
pub const CATALOGUE_MAX_BYTES: usize = 32 * 1024;

/// The most `{` and `(` one message may hold. Fluent's parser recurses on
/// each of them with no limit of its own, so a deeper message would overflow
/// the stack and abort the process.
const MESSAGE_MAX_OPENERS: usize = 128;

/// The most `{` and `(` a whole plugin catalogue may hold. Formatting follows
/// references from message to message and recurses on each level, so the
/// bound of one message does not hold there. Reference cycles are refused by
/// `fluent-bundle`, so the recursion never goes past this total: 4 KiB per
/// level of a 2 MiB thread stack.
const PLUGIN_MAX_OPENERS: usize = 512;

/// The language every catalogue set has, and the fallback of a missing
/// message or a failed translation.
pub const FALLBACK_LANGUAGE: Lang = Lang::En;

/// Why a catalogue or a message could not be read or formatted.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CatalogueError {
    /// The catalogue is longer than [`CATALOGUE_MAX_BYTES`] bytes.
    #[error("the catalogue is longer than {CATALOGUE_MAX_BYTES} bytes")]
    TooLarge,
    /// A message, or a whole plugin catalogue, holds too many placeables or
    /// calls to be read safely.
    #[error("the catalogue is nested too deeply")]
    TooNested,
    /// Fluent refused the catalogue: a syntax error or a repeated id.
    #[error("the catalogue is not valid Fluent")]
    Invalid {
        /// The errors Fluent reported.
        errors: Vec<FluentError>,
    },
    /// Two catalogues named the same language.
    #[error("the catalogue for {0:?} is given twice")]
    Duplicate(Lang),
    /// No catalogue was given for [`FALLBACK_LANGUAGE`].
    #[error("the English catalogue is missing")]
    MissingEnglish,
    /// A plugin catalogue could not be read.
    #[error("the catalogue cannot be read")]
    Unreadable,
    /// No message has this id, in the language or in English.
    #[error("no message {0:?}")]
    MissingMessage(String),
    /// The message could not be formatted in the language or in English.
    #[error("message {id:?} cannot be formatted")]
    Format {
        /// The message id.
        id: String,
        /// The errors Fluent reported.
        errors: Vec<FluentError>,
    },
}

/// The text of one catalogue, at most [`CATALOGUE_MAX_BYTES`] bytes: what an
/// untrusted plugin's catalogue is read into before parsing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogueSource(String);

impl CatalogueSource {
    /// Bounds `source`.
    ///
    /// # Errors
    ///
    /// [`CatalogueError::TooLarge`] when `source` holds more bytes than
    /// [`CATALOGUE_MAX_BYTES`].
    pub fn new(source: impl Into<String>) -> Result<Self, CatalogueError> {
        let source = source.into();
        if source.len() > CATALOGUE_MAX_BYTES {
            return Err(CatalogueError::TooLarge);
        }
        Ok(Self(source))
    }

    /// The catalogue text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// One component's catalogue in one language.
pub struct Catalogue {
    lang: Lang,
    bundle: FluentBundle<FluentResource>,
}

impl fmt::Debug for Catalogue {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Catalogue")
            .field("lang", &self.lang)
            .finish_non_exhaustive()
    }
}

/// Whether a message of `source` holds more than [`MESSAGE_MAX_OPENERS`]
/// openers. The count starts again at each line that begins a message: inside
/// a placeable such a line is a syntax error, so no nesting crosses it.
fn nests_too_deeply(source: &str) -> bool {
    let mut in_message = 0;
    pattern_lines(source).any(|line| {
        if begins_message(line) {
            in_message = 0;
        }
        in_message += openers(line);
        in_message > MESSAGE_MAX_OPENERS
    })
}

/// The lines of `source` that are not comments: a first-column `#` is never
/// part of a placeable.
fn pattern_lines(source: &str) -> impl Iterator<Item = &str> {
    source.lines().filter(|line| !line.starts_with('#'))
}

fn openers(line: &str) -> usize {
    line.matches(['{', '(']).count()
}

/// A plugin's catalogue, parsed once its total of openers is bounded.
fn plugin_catalogue(lang: Lang, source: CatalogueSource) -> Result<Catalogue, CatalogueError> {
    if pattern_lines(&source.0).map(openers).sum::<usize>() > PLUGIN_MAX_OPENERS {
        return Err(CatalogueError::TooNested);
    }
    Catalogue::from_source(lang, source)
}

/// A plugin's checked catalogues and the sources they were parsed from, each
/// read once.
fn read_plugin(
    port: &dyn PluginCatalogues,
    plugin: &PluginId,
    languages: &[Lang],
) -> Result<(BTreeMap<Lang, CatalogueSource>, Catalogues), CatalogueError> {
    let Some(english) = port.catalogue(plugin, FALLBACK_LANGUAGE)? else {
        return Err(CatalogueError::MissingEnglish);
    };
    let mut sources = BTreeMap::new();
    let mut bundles = BTreeMap::new();
    let parsed = plugin_catalogue(FALLBACK_LANGUAGE, english.clone())?;
    bundles.insert(FALLBACK_LANGUAGE, parsed);
    sources.insert(FALLBACK_LANGUAGE, english);
    for &lang in languages {
        if bundles.contains_key(&lang) {
            continue;
        }
        let Some(source) = port.catalogue(plugin, lang)? else {
            continue;
        };
        bundles.insert(lang, plugin_catalogue(lang, source.clone())?);
        sources.insert(lang, source);
    }
    Ok((sources, Catalogues { bundles }))
}

/// Whether `line` is `id =` or `-term =` from its first column.
fn begins_message(line: &str) -> bool {
    line.split_once('=').is_some_and(|(id, _)| {
        let id = id.trim_end_matches(' ');
        let id = id.strip_prefix('-').unwrap_or(id);
        id.starts_with(|first: char| first.is_ascii_alphabetic())
            && id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    })
}

impl Catalogue {
    /// Parses one language's catalogue.
    ///
    /// Fluent's parser is error-recovering: every parse error is refused
    /// here, as is a repeated id, so a broken catalogue fails at load rather
    /// than silently missing messages.
    ///
    /// # Errors
    ///
    /// [`CatalogueError::TooLarge`] past [`CATALOGUE_MAX_BYTES`],
    /// [`CatalogueError::TooNested`] past `MESSAGE_MAX_OPENERS`,
    /// [`CatalogueError::Invalid`] when Fluent refuses the text.
    pub fn parse(lang: Lang, source: impl Into<String>) -> Result<Self, CatalogueError> {
        Self::from_source(lang, CatalogueSource::new(source)?)
    }

    /// Parses one language's catalogue from an already bounded source.
    ///
    /// # Errors
    ///
    /// [`CatalogueError::TooNested`] past `MESSAGE_MAX_OPENERS`,
    /// [`CatalogueError::Invalid`] when Fluent refuses the text.
    pub fn from_source(lang: Lang, source: CatalogueSource) -> Result<Self, CatalogueError> {
        if nests_too_deeply(&source.0) {
            return Err(CatalogueError::TooNested);
        }
        let resource = match FluentResource::try_new(source.0) {
            Ok(resource) => resource,
            Err((_, errors)) => {
                return Err(CatalogueError::Invalid {
                    errors: errors.into_iter().map(FluentError::from).collect(),
                });
            }
        };
        let mut bundle: FluentBundle<FluentResource> =
            FluentBundle::new_concurrent(vec![language_identifier(lang)]);
        // No Unicode isolation marks around placeables: Jarvis speaks and
        // shows plain text.
        bundle.set_use_isolating(false);
        if let Err(errors) = bundle.add_resource(resource) {
            return Err(CatalogueError::Invalid { errors });
        }
        Ok(Self { lang, bundle })
    }

    /// The language of this catalogue.
    #[must_use]
    pub const fn lang(&self) -> Lang {
        self.lang
    }

    /// Whether this catalogue has the message `id`.
    #[must_use]
    pub fn has(&self, id: &str) -> bool {
        self.bundle
            .get_message(id)
            .is_some_and(|message| message.value().is_some())
    }

    /// Formats `id` in this catalogue alone.
    fn format(&self, id: &str, args: &FluentArgs<'_>) -> Result<String, CatalogueError> {
        let Some(message) = self.bundle.get_message(id) else {
            return Err(CatalogueError::MissingMessage(id.to_owned()));
        };
        let Some(pattern) = message.value() else {
            return Err(CatalogueError::MissingMessage(id.to_owned()));
        };
        let mut errors = Vec::new();
        let formatted = self.bundle.format_pattern(pattern, Some(args), &mut errors);
        if errors.is_empty() {
            Ok(formatted.into_owned())
        } else {
            Err(CatalogueError::Format {
                id: id.to_owned(),
                errors,
            })
        }
    }
}

/// A component's catalogues in each language, with English as fallback.
#[derive(Debug)]
pub struct Catalogues {
    bundles: BTreeMap<Lang, Catalogue>,
}

impl Catalogues {
    /// Parses the catalogues of each language; [`FALLBACK_LANGUAGE`] is
    /// required.
    ///
    /// # Errors
    ///
    /// [`CatalogueError::MissingEnglish`] without English,
    /// [`CatalogueError::Duplicate`] for one language twice, or the error of
    /// the first catalogue parsed.
    pub fn parse<S>(sources: impl IntoIterator<Item = (Lang, S)>) -> Result<Self, CatalogueError>
    where
        S: Into<String>,
    {
        let mut bundles = BTreeMap::new();
        for (lang, source) in sources {
            let catalogue = Catalogue::parse(lang, source)?;
            if bundles.insert(lang, catalogue).is_some() {
                return Err(CatalogueError::Duplicate(lang));
            }
        }
        if !bundles.contains_key(&FALLBACK_LANGUAGE) {
            return Err(CatalogueError::MissingEnglish);
        }
        Ok(Self { bundles })
    }

    /// Reads a plugin's catalogues through `port`: English is required,
    /// each language of `languages` is used when the plugin ships one, and a
    /// missing language falls back to English.
    ///
    /// # Errors
    ///
    /// [`CatalogueError::MissingEnglish`] when the plugin ships no English
    /// catalogue, [`CatalogueError::Unreadable`] when a catalogue cannot be
    /// read, [`CatalogueError::TooNested`] past `PLUGIN_MAX_OPENERS`, or the
    /// parse error of a catalogue the plugin ships.
    pub fn plugin(
        port: &dyn PluginCatalogues,
        plugin: &PluginId,
        languages: &[Lang],
    ) -> Result<Self, CatalogueError> {
        Ok(read_plugin(port, plugin, languages)?.1)
    }

    /// The sources of a plugin's catalogues, checked as
    /// [`Catalogues::plugin`] checks them: what a plugin's window, which
    /// parses them itself, is given.
    ///
    /// # Errors
    ///
    /// Those of [`Catalogues::plugin`].
    pub fn plugin_sources(
        port: &dyn PluginCatalogues,
        plugin: &PluginId,
        languages: &[Lang],
    ) -> Result<BTreeMap<Lang, CatalogueSource>, CatalogueError> {
        Ok(read_plugin(port, plugin, languages)?.0)
    }

    /// Adds or replaces the catalogue of its language.
    pub fn insert(&mut self, catalogue: Catalogue) {
        self.bundles.insert(catalogue.lang(), catalogue);
    }

    /// The languages that have a catalogue.
    pub fn languages(&self) -> impl Iterator<Item = Lang> + '_ {
        self.bundles.keys().copied()
    }

    /// Whether `id` exists in `lang` or in the English fallback.
    #[must_use]
    pub fn has(&self, lang: Lang, id: &str) -> bool {
        [lang, FALLBACK_LANGUAGE].into_iter().any(|candidate| {
            self.bundles
                .get(&candidate)
                .is_some_and(|catalogue| catalogue.has(id))
        })
    }

    /// Formats `id` in `lang`, falling back to English when the language
    /// lacks the message or Fluent reports an error formatting it.
    ///
    /// # Errors
    ///
    /// [`CatalogueError::MissingMessage`] when neither has the message,
    /// [`CatalogueError::Format`] when formatting fails in both.
    pub fn format(
        &self,
        lang: Lang,
        id: &str,
        args: &MessageArgs<'_>,
    ) -> Result<String, CatalogueError> {
        let mut failure = None;
        for candidate in [lang, FALLBACK_LANGUAGE] {
            let Some(catalogue) = self.bundles.get(&candidate) else {
                continue;
            };
            match catalogue.format(id, &args.0) {
                Ok(text) => return Ok(text),
                Err(CatalogueError::MissingMessage(_)) => {}
                Err(error @ CatalogueError::Format { .. }) => failure = Some(error),
                Err(error) => return Err(error),
            }
        }
        match failure {
            Some(error) => Err(error),
            None => Err(CatalogueError::MissingMessage(id.to_owned())),
        }
    }
}

/// The named values of a Fluent message.
#[derive(Debug, Default)]
pub struct MessageArgs<'a>(FluentArgs<'a>);

impl<'a> MessageArgs<'a> {
    /// No arguments.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a text value.
    #[must_use]
    pub fn text(mut self, name: &'a str, value: &'a str) -> Self {
        self.0.set(name, value);
        self
    }

    /// Adds a whole number, for a plural selector.
    #[must_use]
    pub fn number(mut self, name: &'a str, value: i64) -> Self {
        self.0.set(name, value);
        self
    }

    /// Adds a decimal number.
    #[must_use]
    pub fn decimal(mut self, name: &'a str, value: f64) -> Self {
        self.0.set(name, value);
        self
    }
}

/// Where a plugin's catalogues are read from its installed folder (ADR-0175).
///
/// The catalogue is untrusted input: the implementation reads at most
/// [`CATALOGUE_MAX_BYTES`] bytes per file and returns a bounded
/// [`CatalogueSource`]. A plugin without a catalogue for `lang` returns
/// `Ok(None)`, so the caller falls back to English. Small, blocking file
/// I/O: an async caller runs it on a blocking thread.
pub trait PluginCatalogues: Send + Sync {
    /// Reads `plugin`'s catalogue for `lang`, at most [`CATALOGUE_MAX_BYTES`]
    /// bytes, or `None` when the plugin has none for that language.
    ///
    /// # Errors
    ///
    /// [`CatalogueError::Unreadable`] when the file exists but cannot be
    /// read, [`CatalogueError::TooLarge`] when it is past the bound.
    fn catalogue(
        &self,
        plugin: &PluginId,
        lang: Lang,
    ) -> Result<Option<CatalogueSource>, CatalogueError>;
}

/// The locale identifier Fluent reads messages with (`fr`, `en`).
fn language_identifier(lang: Lang) -> LanguageIdentifier {
    // Every `Lang::code` is a language subtag that parses; a test holds it.
    lang.code().parse().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::{
        BTreeMap, CATALOGUE_MAX_BYTES, Catalogue, CatalogueError, CatalogueSource, Catalogues,
        Lang, LanguageIdentifier, MESSAGE_MAX_OPENERS, MessageArgs, PluginCatalogues, PluginId,
        plugin_catalogue,
    };

    fn both() -> Catalogues {
        Catalogues::parse([
            (
                Lang::En,
                "greeting = Hello, { $name }! { $count ->\n    [one] One message.\n   *[other] { $count } messages.\n}",
            ),
            (
                Lang::Fr,
                "greeting = Bonjour, { $name } ! { $count ->\n    [one] Un message.\n   *[other] { $count } messages.\n}",
            ),
        ])
        .unwrap()
    }

    struct Fake {
        sources: BTreeMap<(String, Lang), CatalogueSource>,
        unreadable: bool,
    }

    impl PluginCatalogues for Fake {
        fn catalogue(
            &self,
            plugin: &PluginId,
            lang: Lang,
        ) -> Result<Option<CatalogueSource>, CatalogueError> {
            if self.unreadable {
                return Err(CatalogueError::Unreadable);
            }
            Ok(self
                .sources
                .get(&(plugin.as_str().to_owned(), lang))
                .cloned())
        }
    }

    #[test]
    fn a_message_formats_its_arguments_and_plural() {
        let catalogues = both();
        let two = MessageArgs::new().text("name", "Ada").number("count", 2);
        assert_eq!(
            catalogues.format(Lang::Fr, "greeting", &two).unwrap(),
            "Bonjour, Ada ! 2 messages."
        );
        let one = MessageArgs::new().text("name", "Ada").number("count", 1);
        assert_eq!(
            catalogues.format(Lang::En, "greeting", &one).unwrap(),
            "Hello, Ada! One message."
        );
        let decimal = MessageArgs::new().decimal("count", 1.5);
        assert!(decimal.0.get("count").is_some());
    }

    #[test]
    fn a_missing_message_or_translation_falls_back_to_english() {
        let catalogues = Catalogues::parse([
            (Lang::En, "only-en = Hello\nsame = Yes"),
            (Lang::Fr, "same = Oui"),
        ])
        .unwrap();
        assert_eq!(
            catalogues
                .format(Lang::Fr, "only-en", &MessageArgs::new())
                .unwrap(),
            "Hello"
        );
        assert_eq!(
            catalogues
                .format(Lang::Fr, "same", &MessageArgs::new())
                .unwrap(),
            "Oui"
        );
        assert!(catalogues.has(Lang::Fr, "only-en"));
        assert!(!catalogues.has(Lang::Fr, "absent"));
        assert!(matches!(
            catalogues.format(Lang::Fr, "absent", &MessageArgs::new()),
            Err(CatalogueError::MissingMessage(id)) if id == "absent"
        ));
    }

    #[test]
    fn a_broken_translation_falls_back_to_english() {
        let catalogues = Catalogues::parse([
            (Lang::En, "hi = Hello { $name }"),
            (Lang::Fr, "hi = Bonjour { $name } { $other }"),
        ])
        .unwrap();
        let args = MessageArgs::new().text("name", "Ada");
        assert_eq!(
            catalogues.format(Lang::Fr, "hi", &args).unwrap(),
            "Hello Ada"
        );
    }

    #[test]
    fn a_catalogue_set_needs_english_once_per_language() {
        assert!(matches!(
            Catalogues::parse([(Lang::Fr, "hi = Bonjour")]),
            Err(CatalogueError::MissingEnglish)
        ));
        assert!(matches!(
            Catalogues::parse([(Lang::En, "hi = Hello"), (Lang::En, "hi = Hi")]),
            Err(CatalogueError::Duplicate(Lang::En))
        ));
    }

    #[test]
    fn a_catalogue_is_bounded_and_refuses_invalid_fluent_and_repeated_ids() {
        let longest = "a".repeat(CATALOGUE_MAX_BYTES);
        assert!(CatalogueSource::new(longest).is_ok());
        let too_long = "a".repeat(CATALOGUE_MAX_BYTES + 1);
        assert_eq!(
            CatalogueSource::new(too_long.clone()).unwrap_err(),
            CatalogueError::TooLarge
        );
        assert_eq!(
            Catalogue::parse(Lang::En, too_long).unwrap_err(),
            CatalogueError::TooLarge
        );
        assert!(matches!(
            Catalogue::parse(Lang::En, "broken = { $name"),
            Err(CatalogueError::Invalid { .. })
        ));
        assert!(matches!(
            Catalogue::parse(Lang::En, "same = One\nsame = Two"),
            Err(CatalogueError::Invalid { .. })
        ));
    }

    #[test]
    fn a_plugin_catalogue_is_read_through_the_port() {
        let plugin = PluginId::new("jarvis.notes");
        let source = |text: &str| CatalogueSource::new(text).unwrap();
        let mut sources = BTreeMap::new();
        sources.insert((plugin.as_str().to_owned(), Lang::En), source("hi = Hello"));
        sources.insert(
            (plugin.as_str().to_owned(), Lang::Fr),
            source("bye = Au revoir"),
        );
        let port = Fake {
            sources,
            unreadable: false,
        };
        let catalogues = Catalogues::plugin(&port, &plugin, &[Lang::Fr, Lang::En]).unwrap();
        assert_eq!(
            catalogues.languages().collect::<Vec<_>>(),
            [Lang::Fr, Lang::En]
        );
        assert_eq!(
            catalogues
                .format(Lang::Fr, "hi", &MessageArgs::new())
                .unwrap(),
            "Hello"
        );
        assert_eq!(
            catalogues
                .format(Lang::Fr, "bye", &MessageArgs::new())
                .unwrap(),
            "Au revoir"
        );

        let sources = Catalogues::plugin_sources(&port, &plugin, &[Lang::Fr]).unwrap();
        assert_eq!(
            sources.get(&Lang::Fr).map(CatalogueSource::as_str),
            Some("bye = Au revoir")
        );
        assert_eq!(sources.len(), 2);

        let missing_english = Fake {
            sources: BTreeMap::new(),
            unreadable: false,
        };
        assert!(matches!(
            Catalogues::plugin(&missing_english, &plugin, &[Lang::Fr]),
            Err(CatalogueError::MissingEnglish)
        ));
        let unreadable = Fake {
            sources: BTreeMap::new(),
            unreadable: true,
        };
        assert!(matches!(
            Catalogues::plugin(&unreadable, &plugin, &[Lang::Fr]),
            Err(CatalogueError::Unreadable)
        ));
    }

    #[test]
    fn a_message_nested_past_the_bound_is_refused_before_fluent_reads_it() {
        use std::fmt::Write as _;

        let nested = format!("a = {}", "{".repeat(30_000));
        assert!(matches!(
            Catalogue::parse(Lang::En, nested),
            Err(CatalogueError::TooNested)
        ));
        // The bound is one message's, not the catalogue's.
        let mut many = String::new();
        for index in 0..=MESSAGE_MAX_OPENERS {
            writeln!(many, "m{index} = {{ $name }}").unwrap();
        }
        assert!(Catalogue::parse(Lang::En, many).is_ok());
        let commented = format!("a = x\n# {}\n", "(".repeat(MESSAGE_MAX_OPENERS + 1));
        assert!(Catalogue::parse(Lang::En, commented).is_ok());
    }

    #[test]
    fn a_plugin_catalogue_is_bounded_in_total_because_references_add_up() {
        use std::fmt::Write as _;

        let mut chain = String::from("m5 = x\n");
        for index in 0..5 {
            let (open, close) = ("{".repeat(120), "}".repeat(120));
            writeln!(chain, "m{index} = {open} m{} {close}", index + 1).unwrap();
        }
        assert!(Catalogue::parse(Lang::En, chain.as_str()).is_ok());
        let bounded = CatalogueSource::new(chain).unwrap();
        assert!(matches!(
            plugin_catalogue(Lang::En, bounded),
            Err(CatalogueError::TooNested)
        ));
    }

    #[test]
    fn every_language_code_parses_as_a_locale_identifier() {
        for lang in Lang::ALL {
            assert!(
                lang.code().parse::<LanguageIdentifier>().is_ok(),
                "{lang:?}"
            );
        }
    }
}
