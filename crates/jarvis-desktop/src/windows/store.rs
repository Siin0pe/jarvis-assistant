//! Windows: the applications of the Microsoft Store. The Start menu shows
//! them with no shortcut file: the shell lists them in its applications
//! folder, and starts one from its application user model ID.

#![expect(
    unsafe_code,
    reason = "the shell's applications folder and its activation manager are unsafe COM interfaces, and no maintained crate wraps both (ADR-0139)"
)]

use std::path::{Path, PathBuf};

use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoTaskMemFree,
};
use windows::Win32::UI::Shell::{
    AO_NONE, ApplicationActivationManager, BHID_EnumItems, FOLDERID_AppsFolder,
    IApplicationActivationManager, IEnumShellItems, IShellItem, KF_FLAG_DEFAULT,
    SHGetKnownFolderItem, SIGDN, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
};
use windows::core::HSTRING;

use super::apartment::Apartment;
use crate::apps::{APPS_MAX, App};
use crate::error::DesktopError;

/// Where the shell keeps the applications: what an application's shortcut
/// starts with when it has no file.
const APPS_FOLDER: &str = r"shell:AppsFolder\";

/// What separates a package from the application in it, in the ID of a
/// packaged application and in no other.
const PACKAGE_MARK: char = '!';

/// The packaged applications of this user.
pub(super) fn apps() -> Result<Vec<App>, DesktopError> {
    // The shell's interfaces ask for a thread of their own.
    let _apartment = Apartment::init(COINIT_APARTMENTTHREADED)?;
    // SAFETY: COM is started on this thread for the whole function, and every
    // interface is released before the apartment.
    let items: IEnumShellItems = unsafe {
        let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)
            .map_err(DesktopError::system(
                "the applications folder could not be reached",
            ))?;
        folder
            .BindToHandler(None, &BHID_EnumItems)
            .map_err(DesktopError::system(
                "the applications folder could not be read",
            ))?
    };
    let mut apps = Vec::new();
    while apps.len() < APPS_MAX {
        let mut next = [None];
        // SAFETY: `items` is a live interface of this apartment, and `next`
        // holds the one item asked for.
        let read = unsafe { items.Next(&mut next, None) };
        read.map_err(DesktopError::system(
            "the applications folder could not be read",
        ))?;
        let [Some(item)] = next else {
            break;
        };
        let app = name_of(&item, SIGDN_PARENTRELATIVEPARSING)
            .filter(|id| id.contains(PACKAGE_MARK))
            .zip(name_of(&item, SIGDN_NORMALDISPLAY))
            .map(|(id, name)| App {
                name,
                shortcut: PathBuf::from(format!("{APPS_FOLDER}{id}")),
            });
        apps.extend(app);
    }
    Ok(apps)
}

/// The `form` of the name of `item`, `None` when it has none.
fn name_of(item: &IShellItem, form: SIGDN) -> Option<String> {
    // SAFETY: `item` is a live interface; the text it gives is ours to free,
    // and is copied before.
    unsafe {
        let text = item.GetDisplayName(form).ok()?;
        let name = text.to_string().ok();
        CoTaskMemFree(Some(text.as_ptr().cast_const().cast()));
        name
    }
}

/// The ID of the packaged application `shortcut` opens, `None` for a
/// shortcut that is a file.
pub(super) fn id_of(shortcut: &Path) -> Option<&str> {
    shortcut.to_str()?.strip_prefix(APPS_FOLDER)
}

/// Starts the packaged application `id`, or brings it to the front when it
/// allows one instance.
pub(super) fn start(id: &str) -> Result<(), DesktopError> {
    let _apartment = Apartment::init(COINIT_APARTMENTTHREADED)?;
    // SAFETY: COM is started on this thread for the whole block, the
    // interface is released before the apartment, and the texts outlive the
    // call.
    unsafe {
        let manager: IApplicationActivationManager =
            CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_ALL)
                .map_err(DesktopError::system("the application could not be reached"))?;
        let _process: u32 = manager
            .ActivateApplication(&HSTRING::from(id), &HSTRING::new(), AO_NONE)
            .map_err(DesktopError::system("the application could not be started"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_application_with_no_file_has_an_id() {
        let packaged = Path::new(r"shell:AppsFolder\Vendor.Music_abc123!Music");
        assert_eq!(id_of(packaged), Some("Vendor.Music_abc123!Music"));
        assert_eq!(id_of(Path::new(r"C:\Menu\Notes.lnk")), None);
    }

    /// A Windows with no Store, a server's, lists none.
    #[test]
    fn every_application_listed_can_be_started_by_its_id() {
        for app in apps().expect("the applications folder is read") {
            assert!(!app.name.is_empty(), "{app:?}");
            assert!(
                id_of(&app.shortcut).is_some_and(|id| id.contains(PACKAGE_MARK)),
                "{app:?}"
            );
        }
    }
}
