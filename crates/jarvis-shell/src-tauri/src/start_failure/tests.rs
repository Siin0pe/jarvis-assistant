//! What the start failure's box says, on every system.

use std::fs;

use jarvis_storage::Config;

use super::{TITLE, message};

#[test]
fn the_title_is_in_french() {
    assert_eq!(TITLE, "Jarvis n'a pas pu démarrer");
}

#[test]
fn an_error_says_what_to_do_then_the_detail() {
    let error = anyhow::anyhow!("model server missing").context("cannot start the core");

    assert_eq!(
        message(&error),
        "Relance Jarvis. Si l'erreur revient, réinstalle-le.\n\n\
         Détail :\ncannot start the core: model server missing"
    );
}

#[test]
fn a_toml_error_asks_to_fix_the_line_and_quotes_it() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    fs::write(&path, "activeProfile = [\n").unwrap();
    let error = anyhow::Error::new(Config::load(&path).unwrap_err());

    let text = message(&error);

    assert!(
        text.starts_with(
            "Corrige la ligne indiquée ci-dessous, puis relance Jarvis.\n\nDétail :\n"
        ),
        "{text}"
    );
    assert!(text.contains("activeProfile = ["), "{text}");
}
