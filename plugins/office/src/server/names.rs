//! The tools' names: each written once, here, and read by the list the
//! model sees (`tools.rs`) and by the dispatch.

use jarvis_protocol_derive::WireName;
use serde::Deserialize;

/// The tools of this plugin, in the order the model sees them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, WireName)]
#[wire_name(get = "name", from = "from_name", all = "ALL")]
pub(super) enum OfficeTool {
    #[serde(rename = "office.list_open")]
    ListOpen,
    #[serde(rename = "docx.read")]
    DocxRead,
    #[serde(rename = "docx.edit")]
    DocxEdit,
    #[serde(rename = "docx.read_file")]
    DocxReadFile,
    #[serde(rename = "docx.edit_file")]
    DocxEditFile,
    #[serde(rename = "pptx.read")]
    PptxRead,
    #[serde(rename = "pptx.edit")]
    PptxEdit,
    #[serde(rename = "xlsx.read")]
    XlsxRead,
    #[serde(rename = "xlsx.write")]
    XlsxWrite,
    #[serde(rename = "xlsx.write_formula")]
    XlsxWriteFormula,
    #[serde(rename = "xlsx.read_file")]
    XlsxReadFile,
    #[serde(rename = "xlsx.write_file")]
    XlsxWriteFile,
    #[serde(rename = "xlsx.write_formula_file")]
    XlsxWriteFormulaFile,
    #[serde(rename = "pptx.read_file")]
    PptxReadFile,
    #[serde(rename = "pptx.edit_file")]
    PptxEditFile,
}
