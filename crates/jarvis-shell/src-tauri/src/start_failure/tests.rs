//! What the start failure's box says, on every system.

use std::fs;

use jarvis_protocol::Lang;
use jarvis_storage::{Config, DataDir};

use super::{language_from, locale_language, message, title};

fn texts() -> jarvis_protocol::Catalogues {
    crate::i18n::catalogues().unwrap()
}

#[test]
fn the_title_comes_from_the_catalogues_in_both_languages() {
    let texts = texts();
    assert_eq!(
        title(&texts, Lang::Fr).unwrap(),
        "Jarvis n'a pas pu démarrer"
    );
    assert_eq!(title(&texts, Lang::En).unwrap(), "Jarvis could not start");
}

#[test]
fn an_error_says_what_to_do_then_the_detail() {
    let texts = texts();
    let error = anyhow::anyhow!("model server missing").context("cannot start the core");

    assert_eq!(
        message(&texts, Lang::Fr, &error).unwrap(),
        "Relance Jarvis. Si l'erreur revient, réinstalle-le.\n\n\
         Détail :\ncannot start the core: model server missing"
    );
    assert_eq!(
        message(&texts, Lang::En, &error).unwrap(),
        "Start Jarvis again. If the error comes back, reinstall it.\n\n\
         Details:\ncannot start the core: model server missing"
    );
}

#[test]
fn a_toml_error_asks_to_fix_the_line_and_quotes_it() {
    let texts = texts();
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    fs::write(&path, "activeProfile = [\n").unwrap();
    let error = anyhow::Error::new(Config::load(&path).unwrap_err());

    let text = message(&texts, Lang::Fr, &error).unwrap();

    assert!(
        text.starts_with(
            "Corrige la ligne indiquée ci-dessous, puis relance Jarvis.\n\nDétail :\n"
        ),
        "{text}"
    );
    assert!(text.contains("activeProfile = ["), "{text}");
    let english = message(&texts, Lang::En, &error).unwrap();
    assert!(
        english.starts_with("Fix the line shown below, then start Jarvis again.\n\nDetails:\n"),
        "{english}"
    );
    assert!(english.contains("activeProfile = ["), "{english}");
}

#[test]
fn an_unreadable_configuration_takes_the_systems_language() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::write(root.join("config.toml"), "activeProfile = [\n").unwrap();
    assert_eq!(language_from(DataDir::open(root), Lang::Fr), Lang::Fr);
    assert_eq!(language_from(DataDir::open(root), Lang::En), Lang::En);
}

#[test]
fn a_missing_configuration_takes_the_systems_language() {
    let temp = tempfile::tempdir().unwrap();
    assert_eq!(
        language_from(DataDir::open(temp.path()), Lang::Fr),
        Lang::Fr
    );
}

#[test]
fn a_readable_configuration_keeps_its_language() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::write(root.join("config.toml"), "[settings]\nlanguage = \"en\"\n").unwrap();
    assert_eq!(language_from(DataDir::open(root), Lang::Fr), Lang::En);
    fs::write(root.join("config.toml"), "[settings]\nlanguage = \"fr\"\n").unwrap();
    assert_eq!(language_from(DataDir::open(root), Lang::En), Lang::Fr);
}

#[test]
fn a_french_locale_asks_for_french_and_any_other_for_english() {
    for locale in ["fr_FR.UTF-8", "fr_CA", "fr-FR", "fr"] {
        assert_eq!(locale_language(locale), Lang::Fr, "{locale}");
    }
    for locale in ["en_US.UTF-8", "en-US", "de_DE@euro", "C", ""] {
        assert_eq!(locale_language(locale), Lang::En, "{locale}");
    }
}
