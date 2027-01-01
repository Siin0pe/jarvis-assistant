//! Windows: the applications of the Microsoft Store. The Start menu shows
//! them with no shortcut file: the shell lists them in its applications
//! folder, and starts one from its application user model ID. A process of one
//! has that ID too, so a window is named as the menu names its application,
//! whatever its program's file says of itself.

#![expect(
    unsafe_code,
    reason = "the shell's applications folder, its activation manager and the ID of a packaged process are unsafe interfaces, and no maintained crate wraps them (ADR-0235)"
)]

use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{ERROR_SUCCESS, HANDLE};
use windows::Win32::Storage::Packaging::Appx::{
    APPLICATION_USER_MODEL_ID_MAX_LENGTH, GetApplicationUserModelId,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_APARTMENTTHREADED, CoCreateInstance, CoTaskMemFree,
};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::Shell::{
    AO_NONE, ApplicationActivationManager, BHID_EnumItems, FOLDERID_AppsFolder,
    IApplicationActivationManager, IEnumShellItems, IShellItem, KF_FLAG_DEFAULT,
    SHCreateItemFromParsingName, SHGetKnownFolderItem, SIGDN, SIGDN_NORMALDISPLAY,
    SIGDN_PARENTRELATIVEPARSING,
};
use windows::core::{HSTRING, Owned, PWSTR};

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

/// The name the menu gives the packaged application `process` runs, `None`
/// for a program without a package, or one the menu does not show. Asked on a
/// thread that runs COM for several threads (MTA), it is always `None`: the
/// window then keeps the name its program gives.
pub(super) fn menu_name(process: u32) -> Option<String> {
    name_of_id(&id_of_process(process)?)
}

/// The name the menu gives the packaged application `id`.
fn name_of_id(id: &str) -> Option<String> {
    let _apartment = Apartment::init(COINIT_APARTMENTTHREADED).ok()?;
    // SAFETY: COM is started on this thread for the whole function, the text
    // outlives the call, and the interface is released before the apartment.
    let item: IShellItem = unsafe {
        SHCreateItemFromParsingName(&HSTRING::from(format!("{APPS_FOLDER}{id}")), None).ok()?
    };
    name_of(&item, SIGDN_NORMALDISPLAY).filter(|name| !name.trim().is_empty())
}

/// The ID of the packaged application `process` runs, `None` without a
/// package.
fn id_of_process(process: u32) -> Option<String> {
    let mut id = [0_u16; APPLICATION_USER_MODEL_ID_MAX_LENGTH as usize];
    let mut length = APPLICATION_USER_MODEL_ID_MAX_LENGTH;
    // SAFETY: the handle is ours alone, open during the call and closed by
    // its owner, and `length` is the size of `id`, both live meanwhile.
    let read = unsafe {
        let process: Owned<HANDLE> =
            Owned::new(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?);
        GetApplicationUserModelId(*process, &raw mut length, Some(PWSTR(id.as_mut_ptr())))
    };
    if read != ERROR_SUCCESS {
        return None;
    }
    // The length counts the zero that ends the text.
    let end = usize::try_from(length).ok()?.checked_sub(1)?;
    String::from_utf16(id.get(..end)?).ok()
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
    use super::{
        Apartment, COINIT_APARTMENTTHREADED, PACKAGE_MARK, Path, apps, id_of, id_of_process,
        menu_name, name_of_id,
    };

    #[test]
    fn only_an_application_with_no_file_has_an_id() {
        let packaged = Path::new(r"shell:AppsFolder\Vendor.Music_abc123!Music");
        assert_eq!(id_of(packaged), Some("Vendor.Music_abc123!Music"));
        assert_eq!(id_of(Path::new(r"C:\Menu\Notes.lnk")), None);
    }

    #[test]
    fn a_program_without_a_package_has_no_menu_name() {
        assert_eq!(id_of_process(std::process::id()), None);
        assert_eq!(menu_name(std::process::id()), None);
        // No process has this number.
        assert_eq!(menu_name(u32::MAX), None);
    }

    /// The name read from an ID is the one listed: what a window is compared
    /// with. A Windows with no Store lists none.
    #[test]
    fn an_id_gives_back_the_name_the_menu_shows() {
        let _apartment = Apartment::init(COINIT_APARTMENTTHREADED).expect("COM started");
        for app in apps().expect("the applications folder is read") {
            let id = id_of(&app.shortcut).expect("an ID");
            assert_eq!(name_of_id(id).as_ref(), Some(&app.name), "{id}");
        }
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
