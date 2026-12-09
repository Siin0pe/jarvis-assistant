//! Word through `COM`, the way its object model is meant to be driven from a
//! script: an `IDispatch` is called late-bound, Word's own `Find` does the
//! targeted replacement and formatting, and `TrackRevisions` is switched on
//! around every plan.
//!
//! Every call runs on the blocking pool of the `MCP` server, so its `COM`
//! apartment is initialized and released on that same thread (JAR-26,
//! research `plugins.md`: a dedicated `STA` thread, here one per call).

#![expect(
    unsafe_code,
    reason = "Word is driven through COM, an unsafe system API"
)]

mod com;

use tokio_util::sync::CancellationToken;
use windows::Win32::System::Com::{
    CLSIDFromProgID, COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize, IDispatch,
};
use windows::Win32::System::Ole::GetActiveObject;
use windows::core::{HSTRING, IUnknown, Interface};

use self::com::{Dispatch, Value};
use super::ports::{OpenDocument, Selector, Word};
use crate::edit::{Document, EditPlan, apply_plan};
use crate::error::OfficeError;
use crate::format::Format;

/// `wdReplaceAll` in Word's object model.
const WD_REPLACE_ALL: i32 = 2;

/// `wdFindStop` in Word's object model.
const WD_FIND_STOP: i32 = 0;

/// `wdCollapseEnd`: a found range collapsed to its end, where the next search
/// starts.
const WD_COLLAPSE_END: i32 = 0;

/// At most how many occurrences one format change touches: a `Find` that
/// keeps returning the same match would otherwise loop forever.
const FORMAT_LIMIT: usize = 1_000;

/// `MK_E_UNAVAILABLE`: no running Word in the Running Object Table.
const MK_E_UNAVAILABLE: i32 = i32::from_ne_bytes(0x8004_01E3_u32.to_ne_bytes());

/// The implementation of [`Word`] over `COM`.
#[derive(Debug)]
pub(crate) struct SystemWord;

impl Word for SystemWord {
    fn list_open(&self) -> Result<Vec<OpenDocument>, OfficeError> {
        with_app(|application| {
            let documents = application.get("Documents")?.object()?;
            open_documents(&documents)
        })
    }

    fn read(&self, selector: &Selector) -> Result<String, OfficeError> {
        with_app(|application| find_document(application, selector)?.text())
    }

    fn edit(
        &self,
        selector: &Selector,
        plan: &EditPlan,
        cancel: &CancellationToken,
    ) -> Result<Vec<String>, OfficeError> {
        with_app(|application| {
            let document = find_document(application, selector)?;
            apply_plan(&document, plan, cancel)
        })
    }
}

/// Runs `work` in a `COM` apartment of its own: Word's objects never leave the
/// thread that reached them.
fn with_app<T>(work: impl FnOnce(&Dispatch) -> Result<T, OfficeError>) -> Result<T, OfficeError> {
    let _apartment = Apartment::init()?;
    let application = active_word()?;
    work(&application)
}

/// A `COM` apartment, released when the call ends, errors and panics included.
struct Apartment;

impl Apartment {
    fn init() -> Result<Self, OfficeError> {
        // SAFETY: no reserved value, and the apartment is released by `Drop`.
        let initialized = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        initialized
            .ok()
            .map_err(|error| OfficeError::Word(format!("COM could not start: {error}")))?;
        Ok(Self)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: this thread initialized COM once, and this balances it.
        unsafe { CoUninitialize() };
    }
}

/// The running Word, through its automation interface.
fn active_word() -> Result<Dispatch, OfficeError> {
    let progid = HSTRING::from("Word.Application");
    // SAFETY: `progid` is a wide string that lives for the call.
    let clsid = unsafe { CLSIDFromProgID(&progid) }.map_err(|error| {
        OfficeError::Word(format!("Word.Application is not registered: {error}"))
    })?;
    let mut unknown: Option<IUnknown> = None;
    // SAFETY: `clsid` is valid and `unknown` is a valid out parameter.
    unsafe { GetActiveObject(&raw const clsid, None, &raw mut unknown) }.map_err(|error| {
        if error.code().0 == MK_E_UNAVAILABLE {
            OfficeError::WordNotRunning
        } else {
            OfficeError::Word(format!("Word cannot be reached: {error}"))
        }
    })?;
    let unknown = unknown.ok_or(OfficeError::WordNotRunning)?;
    let dispatch: IDispatch = unknown.cast().map_err(|error| {
        OfficeError::Word(format!("Word's automation interface is missing: {error}"))
    })?;
    Ok(Dispatch::from_dispatch(dispatch))
}

/// The open documents, in Word's order.
fn open_documents(collection: &Dispatch) -> Result<Vec<OpenDocument>, OfficeError> {
    let count = collection.get("Count")?.count()?;
    let mut open = Vec::new();
    for index in 1..=count {
        let document = collection
            .call("Item", vec![Value::integer(index)])?
            .object()?;
        open.push(OpenDocument {
            name: document.get("Name")?.text()?,
            path: document.get("FullName")?.text()?,
        });
    }
    Ok(open)
}

/// The open document `selector` names.
fn find_document(application: &Dispatch, selector: &Selector) -> Result<WordDocument, OfficeError> {
    let collection = application.get("Documents")?.object()?;
    let count = collection.get("Count")?.count()?;
    for index in 1..=count {
        let document = collection
            .call("Item", vec![Value::integer(index)])?
            .object()?;
        if is_document(selector, &document)? {
            return Ok(WordDocument { document });
        }
    }
    Err(OfficeError::NoDocument(selector.describe()))
}

/// Whether `document` is the one `selector` names.
fn is_document(selector: &Selector, document: &Dispatch) -> Result<bool, OfficeError> {
    match selector {
        Selector::Name(name) => {
            let shown = document.get("Name")?.text()?;
            Ok(shown.to_lowercase() == name.to_lowercase())
        }
        Selector::Path(path) => {
            let full = document.get("FullName")?.text()?;
            if full.is_empty() {
                return Ok(false);
            }
            // A document never saved is named `Document1`, a path that
            // does not exist: it is not the one asked for, and not an error
            // that would hide the documents after it.
            let Ok(opened) = canonical(&full) else {
                return Ok(false);
            };
            Ok(same_path(&canonical(path)?, &opened))
        }
    }
}

/// The canonical form of a path the model gave, or of a document's own path.
fn canonical(path: &str) -> Result<String, OfficeError> {
    std::fs::canonicalize(path)
        .map(|path| path.to_string_lossy().into_owned())
        .map_err(|source| OfficeError::Path {
            path: path.to_owned(),
            source,
        })
}

/// Two paths for the same file. Windows ignores case and both separators,
/// and `canonicalize` may keep the `\\?\` prefix on one side only.
fn same_path(left: &str, right: &str) -> bool {
    normalize(left) == normalize(right)
}

/// A path as Windows compares it.
fn normalize(path: &str) -> String {
    path.strip_prefix(r"\\?\")
        .unwrap_or(path)
        .replace('/', "\\")
        .to_lowercase()
}

/// One open document, as the tools see it.
struct WordDocument {
    document: Dispatch,
}

impl WordDocument {
    /// The document's whole text.
    ///
    /// # Errors
    ///
    /// `OfficeError::Word` when Word refuses the read.
    fn text(&self) -> Result<String, OfficeError> {
        let content = self.document.get("Content")?.object()?;
        content.get("Text")?.text()
    }
}

impl Document for WordDocument {
    fn track_changes(&self) -> Result<bool, OfficeError> {
        self.document.get("TrackRevisions")?.truth()
    }

    fn set_track_changes(&self, on: bool) -> Result<(), OfficeError> {
        self.document.put("TrackRevisions", Value::boolean(on))
    }

    fn replace(&self, find: &str, replace: &str) -> Result<(), OfficeError> {
        let content = self.document.get("Content")?.object()?;
        let search = content.get("Find")?.object()?;
        let found = search
            .call_named(
                "Execute",
                vec![
                    ("FindText", Value::string(find)),
                    ("ReplaceWith", Value::string(replace)),
                    ("Replace", Value::integer(WD_REPLACE_ALL)),
                    ("Wrap", Value::integer(WD_FIND_STOP)),
                ],
            )?
            .truth()?;
        if found {
            Ok(())
        } else {
            Err(OfficeError::NotFound(find.to_owned()))
        }
    }

    fn insert(&self, text: &str) -> Result<(), OfficeError> {
        let content = self.document.get("Content")?.object()?;
        content.call("InsertAfter", vec![Value::string(text)])?;
        Ok(())
    }

    fn format(&self, find: &str, format: &Format) -> Result<usize, OfficeError> {
        let content = self.document.get("Content")?.object()?;
        let search = content.get("Find")?.object()?;
        let mut count = 0_usize;
        while search
            .call_named(
                "Execute",
                vec![
                    ("FindText", Value::string(find)),
                    ("Forward", Value::boolean(true)),
                    ("Wrap", Value::integer(WD_FIND_STOP)),
                ],
            )?
            .truth()?
        {
            let font = content.get("Font")?.object()?;
            apply_format(&font, format)?;
            // `Find` redefines the range to the match it found: left as it
            // is, the next search stays inside it and finds it again.
            content.call("Collapse", vec![Value::integer(WD_COLLAPSE_END)])?;
            count += 1;
            if count >= FORMAT_LIMIT {
                break;
            }
        }
        if count == 0 {
            Err(OfficeError::NotFound(find.to_owned()))
        } else {
            Ok(count)
        }
    }
}

/// Writes the formatting the model gave onto one `Font` object.
fn apply_format(font: &Dispatch, format: &Format) -> Result<(), OfficeError> {
    if let Some(bold) = format.bold {
        font.put("Bold", Value::boolean(bold))?;
    }
    if let Some(italic) = format.italic {
        font.put("Italic", Value::boolean(italic))?;
    }
    if let Some(underline) = format.underline {
        // `wdUnderlineSingle` is 1, not `True`'s -1.
        font.put("Underline", Value::integer(i32::from(u8::from(underline))))?;
    }
    if let Some(name) = &format.font {
        font.put("Name", Value::string(name))?;
    }
    if let Some(size) = format.size {
        font.put("Size", Value::number(size))?;
    }
    Ok(())
}
