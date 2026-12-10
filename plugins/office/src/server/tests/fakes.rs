//! Fakes of the three Office applications, so the server's tests never need
//! a real Office.

use std::sync::Arc;

use parking_lot::Mutex;
use tokio_util::sync::CancellationToken;

use crate::document::{Kind, OpenDocument, Selector};
use crate::edit::EditPlan;
use crate::error::OfficeError;
use crate::excel::{Cell, CellWrite, Excel, Sheet};
use crate::powerpoint::{PowerPoint, PresentationEdit, Shape, Slide};
use crate::word::Word;

/// A refusal a fake gives.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Failure {
    /// Any refusal, as text.
    Invalid(&'static str),
    /// The application is not running.
    NotRunning(&'static str),
    /// The presentation has no such slide.
    NoSlide(i32),
    /// The workbook has no sheet named `Absente`.
    NoSheet,
}

impl Failure {
    fn error(self) -> OfficeError {
        match self {
            Self::Invalid(message) => OfficeError::Invalid(message.to_owned()),
            Self::NotRunning(app) => OfficeError::NotRunning(app),
            Self::NoSlide(number) => OfficeError::NoSlide(number),
            Self::NoSheet => OfficeError::NoSheet("Absente".to_owned()),
        }
    }
}

fn document(kind: Kind, name: &str, path: &str) -> OpenDocument {
    OpenDocument {
        kind,
        name: name.to_owned(),
        path: path.to_owned(),
    }
}

/// The documents a fake lists, or the refusal it holds.
fn open_documents(
    documents: &[OpenDocument],
    failure: Option<Failure>,
) -> Result<Vec<OpenDocument>, OfficeError> {
    match failure {
        Some(failure) => Err(failure.error()),
        None => Ok(documents.to_vec()),
    }
}

/// A Word that returns fixed documents and records the edits it is given.
#[derive(Debug)]
pub(crate) struct FakeWord {
    pub(crate) documents: Vec<OpenDocument>,
    pub(crate) text: String,
    pub(crate) failure: Option<Failure>,
    pub(crate) edited: Arc<Mutex<Vec<String>>>,
}

impl FakeWord {
    pub(crate) fn new() -> (Self, Arc<Mutex<Vec<String>>>) {
        let edited = Arc::new(Mutex::new(Vec::new()));
        (
            Self {
                documents: vec![document(
                    Kind::Word,
                    "Rapport.docx",
                    "C:\\Docs\\Rapport.docx",
                )],
                text: "Bonjour".to_owned(),
                failure: None,
                edited: Arc::clone(&edited),
            },
            edited,
        )
    }

    pub(crate) fn empty() -> Self {
        Self {
            documents: Vec::new(),
            text: String::new(),
            failure: None,
            edited: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub(crate) fn failing(message: &'static str) -> Self {
        let (mut word, _edited) = Self::new();
        word.failure = Some(Failure::Invalid(message));
        word
    }

    pub(crate) fn not_running() -> Self {
        let (mut word, _edited) = Self::new();
        word.failure = Some(Failure::NotRunning("Word"));
        word
    }
}

impl Word for FakeWord {
    fn list_open(&self) -> Result<Vec<OpenDocument>, OfficeError> {
        open_documents(&self.documents, self.failure)
    }

    fn read(&self, _selector: &Selector) -> Result<String, OfficeError> {
        match self.failure {
            Some(failure) => Err(failure.error()),
            None => Ok(self.text.clone()),
        }
    }

    fn edit(
        &self,
        selector: &Selector,
        plan: &EditPlan,
        _cancel: &CancellationToken,
    ) -> Result<Vec<String>, OfficeError> {
        if let Some(failure) = self.failure {
            return Err(failure.error());
        }
        self.edited
            .lock()
            .push(format!("{}:{}", selector.describe(), plan.edits.len()));
        Ok(vec!["changed".to_owned()])
    }
}

/// A `PowerPoint` that returns fixed slides and records the edits it is given.
#[derive(Debug)]
pub(crate) struct FakePowerPoint {
    pub(crate) documents: Vec<OpenDocument>,
    pub(crate) slides: Vec<Slide>,
    pub(crate) failure: Option<Failure>,
    pub(crate) edited: Arc<Mutex<Vec<String>>>,
}

impl FakePowerPoint {
    pub(crate) fn new() -> (Self, Arc<Mutex<Vec<String>>>) {
        let edited = Arc::new(Mutex::new(Vec::new()));
        (
            Self {
                documents: vec![document(
                    Kind::PowerPoint,
                    "Présentation.pptx",
                    "C:\\Docs\\Présentation.pptx",
                )],
                slides: vec![
                    Slide {
                        number: 1,
                        shapes: vec![
                            Shape {
                                index: 1,
                                text: "Titre".to_owned(),
                            },
                            Shape {
                                index: 2,
                                text: "Corps".to_owned(),
                            },
                        ],
                    },
                    Slide {
                        number: 2,
                        shapes: Vec::new(),
                    },
                ],
                failure: None,
                edited: Arc::clone(&edited),
            },
            edited,
        )
    }

    pub(crate) fn empty() -> Self {
        Self {
            documents: Vec::new(),
            slides: Vec::new(),
            failure: None,
            edited: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub(crate) fn failing(failure: Failure) -> Self {
        let (mut powerpoint, _edited) = Self::new();
        powerpoint.failure = Some(failure);
        powerpoint
    }
}

impl PowerPoint for FakePowerPoint {
    fn list_open(&self) -> Result<Vec<OpenDocument>, OfficeError> {
        open_documents(&self.documents, self.failure)
    }

    fn read(&self, _selector: &Selector, slide: Option<i32>) -> Result<Vec<Slide>, OfficeError> {
        if let Some(failure) = self.failure {
            return Err(failure.error());
        }
        Ok(self
            .slides
            .iter()
            .filter(|found| slide.is_none_or(|number| number == found.number))
            .cloned()
            .collect())
    }

    fn edit(
        &self,
        selector: &Selector,
        edit: &PresentationEdit,
        _cancel: &CancellationToken,
    ) -> Result<String, OfficeError> {
        if let Some(failure) = self.failure {
            return Err(failure.error());
        }
        self.edited
            .lock()
            .push(format!("{}:{edit:?}", selector.describe()));
        Ok("edited".to_owned())
    }
}

/// An Excel that returns fixed sheets and records the writes it is given.
#[derive(Debug)]
pub(crate) struct FakeExcel {
    pub(crate) documents: Vec<OpenDocument>,
    pub(crate) sheets: Vec<Sheet>,
    pub(crate) failure: Option<Failure>,
    pub(crate) writes: Arc<Mutex<Vec<String>>>,
}

impl FakeExcel {
    pub(crate) fn new() -> (Self, Arc<Mutex<Vec<String>>>) {
        let writes = Arc::new(Mutex::new(Vec::new()));
        (
            Self {
                documents: vec![document(
                    Kind::Excel,
                    "Budget.xlsx",
                    "C:\\Docs\\Budget.xlsx",
                )],
                sheets: vec![Sheet {
                    name: "Feuille1".to_owned(),
                    used_range: "A1:B2".to_owned(),
                    rows: 2,
                    columns: 2,
                    cells: Some(vec![
                        Cell {
                            address: "A1".to_owned(),
                            text: "Poste".to_owned(),
                        },
                        Cell {
                            address: "B2".to_owned(),
                            text: "42".to_owned(),
                        },
                    ]),
                }],
                failure: None,
                writes: Arc::clone(&writes),
            },
            writes,
        )
    }

    pub(crate) fn empty() -> Self {
        Self {
            documents: Vec::new(),
            sheets: Vec::new(),
            failure: None,
            writes: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub(crate) fn failing(failure: Failure) -> Self {
        let (mut excel, _writes) = Self::new();
        excel.failure = Some(failure);
        excel
    }
}

impl Excel for FakeExcel {
    fn list_open(&self) -> Result<Vec<OpenDocument>, OfficeError> {
        open_documents(&self.documents, self.failure)
    }

    fn read(
        &self,
        _selector: &Selector,
        _sheet: Option<&str>,
        _range: Option<&str>,
    ) -> Result<Vec<Sheet>, OfficeError> {
        match self.failure {
            Some(failure) => Err(failure.error()),
            None => Ok(self.sheets.clone()),
        }
    }

    fn write(
        &self,
        selector: &Selector,
        write: &CellWrite,
        _cancel: &CancellationToken,
    ) -> Result<String, OfficeError> {
        if let Some(failure) = self.failure {
            return Err(failure.error());
        }
        self.writes.lock().push(format!(
            "{}:{}!{}:{:?}",
            selector.describe(),
            write.sheet,
            write.cell,
            write.content
        ));
        Ok("written".to_owned())
    }
}
