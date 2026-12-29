//! The windows of the taskbar: as the model reads them, and the one an
//! application's name means.

use std::collections::BTreeMap;

use jarvis_desktop::{App, AppName, Place, Window};
use jarvis_spoken::spoken;

/// Windows listed at most, proposed: as many as the programs, more than a
/// taskbar shows at once.
const LISTED_MAX: usize = 30;

/// Letters of a title given at most, proposed: a page's or a document's name
/// is known by then, and a small model's context is short.
const TITLE_MAX: usize = 100;

/// The windows as the model reads them, and each listed window's name by
/// its `w<id>` for the permission card (ADR-0112, ADR-0149).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Listed {
    pub(crate) text: String,
    pub(crate) names: BTreeMap<String, String>,
}

/// `windows` as the model reads them, a line each, the front one first: the
/// identifier, then the application and its title in « ».
pub(crate) fn listed(windows: &[Window]) -> Listed {
    let mut names = BTreeMap::new();
    let mut lines: Vec<String> = windows
        .iter()
        .take(LISTED_MAX)
        .map(|window| {
            let (app, title) = (one_line(window.app.as_str()), one_line(&window.title));
            let name = if title == app {
                app
            } else {
                format!("{app}: {title}")
            };
            let minimized = match window.place {
                Place::Minimized => " (minimized)",
                Place::OnScreen { .. } => "",
            };
            let id = format!("w{}", window.id);
            names.insert(id.clone(), name.clone());
            format!("- {id}: « {name} »{minimized}")
        })
        .collect();
    if windows.len() > LISTED_MAX {
        lines.push(format!("[{LISTED_MAX} of {} windows]", windows.len()));
    }
    Listed {
        text: lines.join("\n"),
        names,
    }
}

/// Parses a window identifier written by [`listed`] (`w<number>`).
pub(crate) fn parse_window_id(id: &str) -> Option<usize> {
    let digits = id.strip_prefix('w')?;
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// `text` on one line, at most [`TITLE_MAX`] letters: a program writes its
/// title as it likes, and a line of its own would pass for another window.
fn one_line(text: &str) -> String {
    let line = text
        .split(|letter: char| letter.is_control() || letter.is_whitespace())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let mut letters = line.chars();
    let mut short: String = letters.by_ref().take(TITLE_MAX).collect();
    if letters.next().is_some() {
        // In brackets: a bare « … » before the closing « » » ends a sentence
        // for the permission card, which then refuses a spoken « oui ».
        short.push_str("[…]");
    }
    short
}

/// The front window of the application the user calls `name`, `chosen` among
/// the `apps` of the menu, if any is. A window says its program's own name,
/// which is not always the menu's (« Microsoft Word » for « Word », « Nova
/// Internet Browser » for « Navigateur Nova »). The window is the
/// application's when both names are heard the same, else when its name holds
/// `name` in whole words, no other application of the menu is closer to it,
/// and no window of another application does as well. A name read in a title
/// is only ever compared whole: a mail about « Music » is not that
/// application. A window of the Store has the menu's name, and is also known
/// by what its program says, unless its name is another application's of the
/// menu than the `chosen` one.
pub(crate) fn window_of<'a>(
    windows: &'a [Window],
    apps: &[App],
    chosen: Option<&App>,
    name: &str,
) -> Option<&'a Window> {
    let wanted = spoken(name);
    if wanted.is_empty() {
        return None;
    }
    let menu = chosen.map(|app| spoken(&app.name));
    let of_the_menu = |window: &Window| {
        let name = spoken(window.app.as_str());
        apps.iter().any(|app| spoken(&app.name) == name)
    };
    let named: Vec<(&Window, String)> = windows
        .iter()
        .flat_map(|window| {
            let described = window
                .described
                .as_deref()
                .filter(|_| chosen.is_none() || !of_the_menu(window));
            std::iter::once(window.app.as_str())
                .chain(described)
                .map(move |name| (window, spoken(name)))
        })
        .collect();
    let same = named
        .iter()
        .find(|(_, app)| menu.as_ref().unwrap_or(&wanted) == app);
    if let Some((window, _)) = same {
        return Some(window);
    }
    let mut close = named.iter().filter(|(window, app)| {
        matches!(window.app, AppName::Program(_))
            && format!(" {app} ").contains(&format!(" {wanted} "))
            && menu.as_ref().is_none_or(|menu| {
                let shared = shared_words(menu, app);
                apps.iter()
                    .all(|other| shared_words(&spoken(&other.name), app) <= shared)
            })
    });
    let (window, _) = close.next()?;
    close
        .all(|(other, _)| other.app == window.app)
        .then_some(*window)
}

/// How many words of `a` are in `b`.
fn shared_words(a: &str, b: &str) -> usize {
    a.split(' ')
        .filter(|word| b.split(' ').any(|other| other == *word))
        .count()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use jarvis_protocol::{PermissionRequest, PlanId, ToolPlan};

    use super::{
        App, AppName, LISTED_MAX, Place, TITLE_MAX, Window, listed, one_line, parse_window_id,
        window_of,
    };

    fn window(app: &str, title: &str) -> Window {
        Window {
            id: 1,
            app: AppName::Program(app.to_owned()),
            described: None,
            program: String::new(),
            title: title.to_owned(),
            place: Place::OnScreen {
                screen: 1,
                covers: false,
            },
            pinned: false,
        }
    }

    fn app(name: &str) -> App {
        App {
            name: name.to_owned(),
            shortcut: PathBuf::new(),
        }
    }

    /// The title of the window `name` means, `chosen` being its application.
    fn meant<'a>(
        windows: &'a [Window],
        apps: &[App],
        chosen: Option<&str>,
        name: &str,
    ) -> Option<&'a str> {
        let chosen = chosen.map(app);
        window_of(windows, apps, chosen.as_ref(), name).map(|window| window.title.as_str())
    }

    #[test]
    fn an_open_application_is_found_by_its_menu_s_or_its_program_s_name() {
        let windows = [
            window("Nova Internet Browser", "Inbox"),
            window("Music", "A song"),
            window("Microsoft Word", "Letter"),
            window("Nova Internet Browser", "News"),
        ];
        let apps = [
            app("Navigateur Nova"),
            app("Music"),
            app("Word"),
            app("Microsoft Edge"),
        ];
        let named = |chosen, name| meant(&windows, &apps, chosen, name);
        assert_eq!(named(Some("Music"), "musi"), Some("A song"));
        // Of two windows, the front one.
        assert_eq!(named(Some("Navigateur Nova"), "nova"), Some("Inbox"));
        assert_eq!(named(Some("Word"), "word"), Some("Letter"));
        // Not in the menu: known by its window alone.
        assert_eq!(meant(&windows, &[], None, "Music"), Some("A song"));
        assert_eq!(named(Some("Microsoft Edge"), "edge"), None);
        assert_eq!(named(None, "-"), None);
    }

    /// The window of an application of the Store, named `menu` there.
    fn stored(menu: &str, described: &str) -> Window {
        Window {
            described: Some(described.to_owned()),
            ..window(menu, menu)
        }
    }

    /// What Windows 11 says of its own applications: Paint names itself
    /// « mspaint.exe », the notepad « Notepad.exe » (JAR-648).
    #[test]
    fn an_application_of_the_store_is_found_whatever_its_program_says() {
        let mut windows = [
            stored("Paint", "mspaint.exe"),
            stored("Bloc-notes", "Notepad.exe"),
            stored("Terminal", "Windows Terminal Host"),
        ];
        for (index, window) in windows.iter_mut().enumerate() {
            window.id = index + 1;
        }
        let apps = [app("Paint"), app("Bloc-notes"), app("Terminal")];
        for (menu, name) in [
            ("Paint", "paint"),
            ("Bloc-notes", "bloc notes"),
            ("Terminal", "terminal"),
        ] {
            assert_eq!(meant(&windows, &apps, Some(menu), name), Some(menu));
        }
        // Not a name of the menu: known by what the program says.
        let said = meant(&windows, &apps, None, "windows terminal");
        assert_eq!(said, Some("Terminal"));
        let told = listed(&windows);
        assert!(told.text.starts_with("- w1: « Paint »"), "{}", told.text);
        assert_eq!(told.names.get("w1").map(String::as_str), Some("Paint"));
        // Both names hold the word: one application, not two.
        let preview = [stored("Terminal Preview", "Windows Terminal Host")];
        let said = meant(&preview, &[], None, "terminal");
        assert_eq!(said, Some("Terminal Preview"));
    }

    #[test]
    fn a_window_the_menu_names_is_never_another_application_s() {
        let windows = [stored("Notes Pro", "Notes")];
        let apps = [app("Notes"), app("Notes Pro")];
        assert_eq!(meant(&windows, &apps, Some("Notes"), "notes"), None);
        let pro = meant(&windows, &apps, Some("Notes Pro"), "notes pro");
        assert_eq!(pro, Some("Notes Pro"));
    }

    #[test]
    fn another_application_s_window_is_never_taken_for_the_one_asked() {
        let beta = [window("Nova Beta Internet Browser", "Inbox")];
        let both = [app("Navigateur Nova"), app("Navigateur Nova Beta")];
        assert_eq!(meant(&beta, &both, Some("Navigateur Nova"), "nova"), None);
        // « Word » is not a word of « WordPad ».
        let pad = [window("WordPad", "Notes")];
        assert_eq!(meant(&pad, &[app("Word")], Some("Word"), "word"), None);
        // Two programs hold the name: neither is guessed.
        let two = [window("Studio One", "a"), window("Visual Studio", "b")];
        assert_eq!(meant(&two, &[], None, "studio"), None);
    }

    #[test]
    fn a_title_that_holds_a_name_is_not_that_application() {
        let mut mail = window("", "Your receipt");
        mail.app = AppName::Title("Your Music receipt".to_owned());
        let windows = [mail];
        let music = [app("Music")];
        assert_eq!(meant(&windows, &music, Some("Music"), "music"), None);
        assert_eq!(meant(&windows, &[], None, "music"), None);
        assert_eq!(
            meant(&windows, &[], None, "your music receipt"),
            Some("Your receipt")
        );
    }

    #[test]
    fn a_window_is_one_line_with_its_id_and_application_first() {
        let mut minimized = window("Music", "A song");
        minimized.id = 2;
        minimized.place = Place::Minimized;
        let mut notes = window("Notes", "Notes");
        notes.id = 3;
        let mut reader = window("Reader", &"a".repeat(TITLE_MAX + 1));
        reader.id = 4;
        let windows = [
            window("Browser", "Inbox\nMusic: fake\u{7}"),
            minimized,
            notes,
            reader,
        ];
        let long = format!("- w4: « Reader: {}[…] »", "a".repeat(TITLE_MAX));
        let told = listed(&windows);
        assert_eq!(
            told.text.lines().collect::<Vec<_>>(),
            [
                "- w1: « Browser: Inbox Music: fake »",
                "- w2: « Music: A song » (minimized)",
                "- w3: « Notes »",
                long.as_str(),
            ]
        );
        assert_eq!(told.names.get("w3").map(String::as_str), Some("Notes"));
        assert!(
            told.names
                .get("w4")
                .is_some_and(|name| name.starts_with("Reader: ") && name.ends_with("[…]"))
        );
        let many: Vec<Window> = (1..=LISTED_MAX + 1)
            .map(|id| {
                let mut window = window("Notes", "Notes");
                window.id = id;
                window
            })
            .collect();
        let told = listed(&many);
        assert!(told.text.ends_with("[30 of 31 windows]"));
        assert_eq!(told.names.len(), LISTED_MAX);
    }

    #[test]
    fn a_card_naming_a_cut_title_still_takes_a_spoken_yes() {
        let title = one_line(&"a".repeat(TITLE_MAX + 1));
        let card = PermissionRequest::new(ToolPlan {
            id: PlanId::new("plan"),
            calls: Vec::new(),
            announcement: format!("Je vais fermer une fenêtre : « {title} », je le fais ?"),
            untrusted_sources: vec!["system.programs".to_owned()],
        });
        assert!(card.spoken_yes);
    }

    #[test]
    fn only_a_plain_window_id_parses() {
        assert_eq!(parse_window_id("w1"), Some(1));
        assert_eq!(parse_window_id("w4200"), Some(4200));
        for bad in ["", "1", "w", "w-1", "w+1", "w1a", " w1"] {
            assert_eq!(parse_window_id(bad), None, "{bad:?}");
        }
    }
}
