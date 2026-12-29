//! The `MCP` side: the tools, their arguments from the model, their results.

use std::fmt::Write as _;
use std::sync::Arc;

use rmcp::ServerHandler;
use rmcp::handler::server::tool::parse_json_object;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ErrorData,
    ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig,
};
use rmcp::service::{RequestContext, RoleServer};
use tokio_util::sync::CancellationToken;

use crate::args::{
    self, DocumentArgs, EditArgs, FileEditArgs, FileReadArgs, PptxEditArgs, PptxFileEditArgs,
    PptxFileReadArgs, PptxReadArgs, XlsxFileReadArgs, XlsxFileWriteArgs, XlsxFileWriteFormulaArgs,
    XlsxReadArgs, XlsxWriteArgs, XlsxWriteFormulaArgs,
};
use crate::document::{OpenDocument, Selector};
use crate::error::OfficeError;
use crate::excel::{Excel, Sheet};
use crate::ooxml::{docx, pptx, xlsx};
use crate::powerpoint::{PowerPoint, Slide};
use crate::word::Word;
use names::OfficeTool;

mod names;
mod tools;

/// What a cancelled call answers to the client that stopped reading it.
const CANCELLED: &str = "the call was cancelled";

/// The Office plugin's `MCP` server.
#[derive(Clone)]
pub(crate) struct OfficeServer {
    /// Word, a fake in tests and `COM` in the application.
    word: Arc<dyn Word>,
    /// `PowerPoint`, a fake in tests and `COM` in the application.
    powerpoint: Arc<dyn PowerPoint>,
    /// Excel, a fake in tests and `COM` in the application.
    excel: Arc<dyn Excel>,
}

/// One parsed request, so the blocking work takes only typed values.
enum Work {
    /// List the open documents.
    ListOpen,
    /// Read one Word document.
    Read(DocumentArgs),
    /// Apply one edit to one Word document.
    Edit(EditArgs),
    /// Read one closed `.docx` file.
    FileRead(FileReadArgs),
    /// Apply one edit to one closed `.docx` file.
    FileEdit(FileEditArgs),
    /// Read one `PowerPoint` presentation.
    PptxRead(PptxReadArgs),
    /// Apply one edit to one `PowerPoint` presentation.
    PptxEdit(PptxEditArgs),
    /// Read one Excel workbook.
    XlsxRead(XlsxReadArgs),
    /// Write one cell value of one Excel workbook.
    XlsxWrite(XlsxWriteArgs),
    /// Write one cell formula of one Excel workbook.
    XlsxWriteFormula(XlsxWriteFormulaArgs),
    /// Read one closed Excel file.
    XlsxFileRead(XlsxFileReadArgs),
    /// Write one cell value of one closed Excel file.
    XlsxFileWrite(XlsxFileWriteArgs),
    /// Write one cell formula of one closed Excel file.
    XlsxFileWriteFormula(XlsxFileWriteFormulaArgs),
    /// Read one closed `PowerPoint` file.
    PptxFileRead(PptxFileReadArgs),
    /// Apply one edit to one closed `PowerPoint` file.
    PptxFileEdit(PptxFileEditArgs),
}

impl OfficeServer {
    /// Builds the server over the three applications.
    pub(crate) fn new(
        word: impl Word + 'static,
        powerpoint: impl PowerPoint + 'static,
        excel: impl Excel + 'static,
    ) -> Self {
        Self {
            word: Arc::new(word),
            powerpoint: Arc::new(powerpoint),
            excel: Arc::new(excel),
        }
    }

    /// Runs `request`, stopping the Office work as soon as `cancel` fires: no
    /// change starts after the token, and Track Changes is still restored.
    async fn dispatch(
        &self,
        request: CallToolRequestParams,
        cancel: CancellationToken,
    ) -> Result<CallToolResponse, ErrorData> {
        let Some(tool) = OfficeTool::from_name(request.name.as_ref()) else {
            return Err(ErrorData::invalid_params(
                format!("unknown tool {}", request.name),
                None,
            ));
        };
        let job = match tool {
            OfficeTool::ListOpen => {
                parse_json_object::<args::EmptyArgs>(request.arguments.unwrap_or_default())?;
                Work::ListOpen
            }
            OfficeTool::DocxRead => {
                Work::Read(parse_json_object(request.arguments.unwrap_or_default())?)
            }
            OfficeTool::DocxEdit => {
                Work::Edit(parse_json_object(request.arguments.unwrap_or_default())?)
            }
            OfficeTool::DocxReadFile => {
                Work::FileRead(parse_json_object(request.arguments.unwrap_or_default())?)
            }
            OfficeTool::DocxEditFile => {
                Work::FileEdit(parse_json_object(request.arguments.unwrap_or_default())?)
            }
            OfficeTool::PptxRead => {
                Work::PptxRead(parse_json_object(request.arguments.unwrap_or_default())?)
            }
            OfficeTool::PptxEdit => {
                Work::PptxEdit(parse_json_object(request.arguments.unwrap_or_default())?)
            }
            OfficeTool::XlsxRead => {
                Work::XlsxRead(parse_json_object(request.arguments.unwrap_or_default())?)
            }
            OfficeTool::XlsxWrite => {
                Work::XlsxWrite(parse_json_object(request.arguments.unwrap_or_default())?)
            }
            OfficeTool::XlsxWriteFormula => {
                Work::XlsxWriteFormula(parse_json_object(request.arguments.unwrap_or_default())?)
            }
            OfficeTool::XlsxReadFile => {
                Work::XlsxFileRead(parse_json_object(request.arguments.unwrap_or_default())?)
            }
            OfficeTool::XlsxWriteFile => {
                Work::XlsxFileWrite(parse_json_object(request.arguments.unwrap_or_default())?)
            }
            OfficeTool::XlsxWriteFormulaFile => {
                let arguments = request.arguments.unwrap_or_default();
                Work::XlsxFileWriteFormula(parse_json_object(arguments)?)
            }
            OfficeTool::PptxReadFile => {
                Work::PptxFileRead(parse_json_object(request.arguments.unwrap_or_default())?)
            }
            OfficeTool::PptxEditFile => {
                Work::PptxFileEdit(parse_json_object(request.arguments.unwrap_or_default())?)
            }
        };
        if cancel.is_cancelled() {
            return Err(cancelled());
        }
        // Every Office call blocks on COM: it runs on the blocking pool, never
        // on an async thread. The token goes with it, so a « stop » still
        // reaches a change not made yet.
        let office = self.clone();
        let token = cancel.clone();
        let task = tokio::task::spawn_blocking(move || run(&office, job, &token));
        let result = tokio::select! {
            () = cancel.cancelled() => return Err(cancelled()),
            result = task => result.map_err(|error| {
                ErrorData::internal_error(format!("the Office task failed: {error}"), None)
            })?,
        };
        Ok(match result {
            Ok(text) => CallToolResult::success(vec![ContentBlock::text(text)]).into(),
            Err(OfficeError::Cancelled) => return Err(cancelled()),
            Err(error) => CallToolResult::error(vec![ContentBlock::text(error.to_string())]).into(),
        })
    }
}

/// Runs one parsed request on the blocking thread.
fn run(
    office: &OfficeServer,
    job: Work,
    cancel: &CancellationToken,
) -> Result<String, OfficeError> {
    if cancel.is_cancelled() {
        return Err(OfficeError::Cancelled);
    }
    match job {
        Work::ListOpen => list(office),
        Work::Read(args) => read(office.word.as_ref(), args.document),
        Work::Edit(args) => edit(office.word.as_ref(), args, cancel),
        Work::FileRead(args) => file_read(&args.path),
        Work::FileEdit(args) => file_edit(args, cancel),
        Work::PptxRead(args) => pptx_read(office.powerpoint.as_ref(), args),
        Work::PptxEdit(args) => pptx_edit(office.powerpoint.as_ref(), args, cancel),
        Work::XlsxRead(args) => xlsx_read(office.excel.as_ref(), args),
        Work::XlsxWrite(args) => xlsx_write(office.excel.as_ref(), args, cancel),
        Work::XlsxWriteFormula(args) => xlsx_write_formula(office.excel.as_ref(), args, cancel),
        Work::XlsxFileRead(args) => xlsx_file_read(args),
        Work::XlsxFileWrite(args) => xlsx_file_write(args, cancel),
        Work::XlsxFileWriteFormula(args) => xlsx_file_write_formula(args, cancel),
        Work::PptxFileRead(args) => pptx_file_read(args),
        Work::PptxFileEdit(args) => pptx_file_edit(args, cancel),
    }
}

/// Lists the open documents of every application, one per line.
fn list(office: &OfficeServer) -> Result<String, OfficeError> {
    let mut documents = Vec::new();
    for result in [
        office.word.list_open(),
        office.powerpoint.list_open(),
        office.excel.list_open(),
    ] {
        match result {
            Ok(mut open) => documents.append(&mut open),
            // An application with nothing open does not hide the others.
            Err(OfficeError::NotRunning(_running)) => {}
            Err(error) => return Err(error),
        }
    }
    if documents.is_empty() {
        return Ok("No Office document is open.".to_owned());
    }
    Ok(documents
        .iter()
        .map(document_line)
        .collect::<Vec<_>>()
        .join("\n"))
}

/// One document as the model reads it.
fn document_line(document: &OpenDocument) -> String {
    if document.path.is_empty() {
        format!("{} — {}", document.kind.name(), document.name)
    } else {
        format!(
            "{} — {} — {}",
            document.kind.name(),
            document.name,
            document.path
        )
    }
}

/// Reads one Word document.
fn read(word: &dyn Word, document: String) -> Result<String, OfficeError> {
    let text = word.read(&Selector::parse(document))?;
    if text.is_empty() {
        Ok("The document is empty.".to_owned())
    } else {
        Ok(text)
    }
}

/// Applies one edit to one Word document.
fn edit(
    word: &dyn Word,
    mut args: EditArgs,
    cancel: &CancellationToken,
) -> Result<String, OfficeError> {
    let selector = Selector::parse(std::mem::take(&mut args.document));
    let change = args.plan()?;
    word.edit(&selector, &change, cancel)
}

/// Reads one closed `.docx` file.
fn file_read(path: &str) -> Result<String, OfficeError> {
    let text = docx::read(path)?;
    if text.is_empty() {
        Ok("The document is empty.".to_owned())
    } else {
        Ok(text)
    }
}

/// Applies one edit to one closed `.docx` file, as tracked changes.
fn file_edit(mut args: FileEditArgs, cancel: &CancellationToken) -> Result<String, OfficeError> {
    let path = std::mem::take(&mut args.path);
    let change = args.plan()?;
    docx::edit(&path, &change, cancel)
}

/// Reads one `PowerPoint` presentation.
fn pptx_read(powerpoint: &dyn PowerPoint, args: PptxReadArgs) -> Result<String, OfficeError> {
    let slide = args.slide()?;
    let selector = Selector::parse(args.document);
    Ok(deck_text(&powerpoint.read(&selector, slide)?))
}

/// Reads one closed `PowerPoint` file.
fn pptx_file_read(args: PptxFileReadArgs) -> Result<String, OfficeError> {
    let (path, slide) = args.check()?;
    Ok(deck_text(&pptx::read(&path, slide)?))
}

/// Applies one edit to one closed `PowerPoint` file.
fn pptx_file_edit(
    args: PptxFileEditArgs,
    cancel: &CancellationToken,
) -> Result<String, OfficeError> {
    let (path, edit) = args.plan()?;
    pptx::edit(&path, &edit, cancel)
}

/// The slides read from a presentation, as the model reads them.
fn deck_text(deck: &[Slide]) -> String {
    if deck.is_empty() {
        return "The presentation has no slides.".to_owned();
    }
    deck.iter().map(slide_text).collect::<Vec<_>>().join("\n")
}

/// One slide as the model reads it.
fn slide_text(slide: &Slide) -> String {
    if slide.shapes.is_empty() {
        return format!("Slide {}: (no text)", slide.number);
    }
    let mut text = format!("Slide {}:", slide.number);
    for shape in &slide.shapes {
        if shape.text.is_empty() {
            write!(text, "\n  shape {}: (empty)", shape.index).ok();
        } else {
            write!(text, "\n  shape {}: {}", shape.index, shape.text).ok();
        }
    }
    text
}

/// Applies one edit to one `PowerPoint` presentation.
fn pptx_edit(
    powerpoint: &dyn PowerPoint,
    mut args: PptxEditArgs,
    cancel: &CancellationToken,
) -> Result<String, OfficeError> {
    let selector = Selector::parse(std::mem::take(&mut args.document));
    let edit = args.plan()?;
    powerpoint.edit(&selector, &edit, cancel)
}

/// Reads one Excel workbook.
fn xlsx_read(excel: &dyn Excel, mut args: XlsxReadArgs) -> Result<String, OfficeError> {
    let selector = Selector::parse(std::mem::take(&mut args.document));
    let (sheet, range) = args.check()?;
    let range = range.map(|range| range.to_string());
    let found = excel.read(&selector, sheet.as_deref(), range.as_deref())?;
    Ok(sheets_text(&found))
}

/// Reads one closed Excel file.
fn xlsx_file_read(args: XlsxFileReadArgs) -> Result<String, OfficeError> {
    let (path, sheet, range) = args.check()?;
    Ok(sheets_text(&xlsx::read(&path, sheet.as_deref(), range)?))
}

/// Writes one cell value of one closed Excel file.
fn xlsx_file_write(
    args: XlsxFileWriteArgs,
    cancel: &CancellationToken,
) -> Result<String, OfficeError> {
    let (path, write) = args.plan()?;
    xlsx::write(&path, &write, cancel)
}

/// Writes one cell formula of one closed Excel file.
fn xlsx_file_write_formula(
    args: XlsxFileWriteFormulaArgs,
    cancel: &CancellationToken,
) -> Result<String, OfficeError> {
    let (path, write) = args.plan()?;
    xlsx::write(&path, &write, cancel)
}

/// The sheets read from a workbook, as the model reads them.
fn sheets_text(sheets: &[Sheet]) -> String {
    if sheets.is_empty() {
        return "The workbook has no sheet.".to_owned();
    }
    sheets.iter().map(sheet_text).collect::<Vec<_>>().join("\n")
}

/// One sheet as the model reads it.
fn sheet_text(sheet: &Sheet) -> String {
    let mut text = format!(
        "Sheet {} — {}, {} row(s), {} column(s)",
        sheet.name, sheet.used_range, sheet.rows, sheet.columns
    );
    if let Some(cells) = &sheet.cells {
        if cells.is_empty() {
            text.push_str("\n  (no value)");
        }
        for cell in cells {
            write!(text, "\n  {} = {}", cell.address, cell.text).ok();
        }
    }
    text
}

/// Writes one cell value of one Excel workbook.
fn xlsx_write(
    excel: &dyn Excel,
    args: XlsxWriteArgs,
    cancel: &CancellationToken,
) -> Result<String, OfficeError> {
    let (document, write) = args.plan()?;
    excel.write(&Selector::parse(document), &write, cancel)
}

/// Writes one cell formula of one Excel workbook.
fn xlsx_write_formula(
    excel: &dyn Excel,
    args: XlsxWriteFormulaArgs,
    cancel: &CancellationToken,
) -> Result<String, OfficeError> {
    let (document, write) = args.plan()?;
    excel.write(&Selector::parse(document), &write, cancel)
}

/// What a cancelled call answers to the client that stopped reading it.
fn cancelled() -> ErrorData {
    ErrorData::internal_error(CANCELLED, None)
}

impl ServerHandler for OfficeServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
    }

    fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> impl Future<Output = Result<ListToolsResult, ErrorData>> + Send + '_ {
        std::future::ready(Ok(ListToolsResult::with_all_items(tools::tools())))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        self.dispatch(request, context.ct).await
    }
}

#[cfg(test)]
mod tests;
