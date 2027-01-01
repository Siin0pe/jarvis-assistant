//! Every catalogue of the repository is read by the Fluent parser Jarvis runs
//! with: `check-i18n.mjs` compares the languages without knowing the whole
//! grammar.

#![expect(clippy::expect_used, reason = "test support outside #[test] functions")]

use std::fs;
use std::path::{Path, PathBuf};

use jarvis_protocol::Lang;
use jarvis_protocol::i18n::Catalogue;

/// The `texts` folders of the repository's components (ADR-0248), the HUD's
/// one per domain under `src/lib/texts/`.
fn folders() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let domains = entries(&root.join("crates/jarvis-shell/src/lib/texts"))
        .into_iter()
        .map(|domain| domain.join("texts"));
    ["crates", "plugins"]
        .iter()
        .flat_map(|parent| entries(&root.join(parent)))
        .flat_map(|component| ["texts", "src-tauri/texts"].map(|texts| component.join(texts)))
        .chain(domains)
        .filter(|folder| folder.is_dir())
        .collect()
}

fn entries(folder: &Path) -> Vec<PathBuf> {
    fs::read_dir(folder)
        .expect("a readable folder")
        .map(|entry| entry.expect("a readable entry").path())
        .collect()
}

#[test]
fn every_catalogue_of_the_repository_is_valid_fluent() {
    let mut read = 0;
    for folder in folders() {
        for lang in Lang::ALL {
            let path = folder.join(format!("{}.ftl", lang.code()));
            if !path.is_file() {
                continue;
            }
            let source = fs::read_to_string(&path).expect("a readable catalogue");
            let parsed = Catalogue::parse(lang, source);
            assert!(parsed.is_ok(), "{}: {parsed:?}", path.display());
            read += 1;
        }
    }
    // The HUD, the core and the shell each have one per language.
    assert!(read >= 3 * Lang::ALL.len(), "{read} catalogues read");
}
