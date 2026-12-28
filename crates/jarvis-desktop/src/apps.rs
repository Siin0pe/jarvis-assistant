//! An application the system lists, and how many are read, whatever the system.

use std::path::PathBuf;

/// Applications read at most, proposed: far above a menu's few hundred,
/// a bound on the time a folder full of links could take.
pub const APPS_MAX: usize = 2_000;

/// An application the system lists: its name and the shortcut that opens it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct App {
    /// The name the user knows it by: as the system's menu writes it.
    pub name: String,
    /// What the system opens: a shortcut, a menu file or a bundle.
    pub shortcut: PathBuf,
}

/// `apps` sorted by name, of two of one name the first.
pub(crate) fn sorted(mut apps: Vec<App>) -> Vec<App> {
    // Stable: the first of two of one name stays first.
    apps.sort_by_cached_key(|app| app.name.to_lowercase());
    apps.dedup_by(|a, b| a.name.to_lowercase() == b.name.to_lowercase());
    apps
}

#[cfg(test)]
mod tests {
    use super::{App, sorted};

    #[test]
    fn of_two_of_one_name_the_first_is_kept() {
        let app = |name: &str, shortcut: &str| App {
            name: name.to_owned(),
            shortcut: shortcut.into(),
        };
        let apps = sorted(vec![
            app("Notes", "mine"),
            app("Éditeur", "e"),
            app("Calc", "c"),
            app("notes", "theirs"),
        ]);
        let kept: Vec<_> = apps.iter().map(|app| app.shortcut.to_str()).collect();
        assert_eq!(kept, [Some("c"), Some("mine"), Some("e")]);
    }
}
