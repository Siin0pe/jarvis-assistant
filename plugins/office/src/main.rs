//! `jarvis-office`, Jarvis's Office plugin: an `MCP` server
//! on stdio that reads and edits the Word, `PowerPoint` and Excel documents
//! the user has open, through `COM`. Word edits force Track Changes on and
//! restore the document's setting afterwards; every edit keeps the existing
//! formatting (spec §6.4.1, EF-18).
//!
//! Its tools are `office.list_open`, `docx.read` and `docx.edit`,
//! `pptx.read` and `pptx.edit`, `xlsx.read`, `xlsx.write` and
//! `xlsx.write_formula`. A document is
//! named by the window name `office.list_open` gives or by its full path,
//! which the plugin canonicalizes before matching. Arguments are parsed with
//! `deny_unknown_fields`, and every change is planned before an application
//! is touched. `COM` lives in `com`, behind the traits of `word::ports`,
//! `powerpoint::ports` and `excel::ports`; Linux and macOS answer
//! « unavailable on this system ».
//!
//! A `.docx` file that is not open is read and edited by `docx.read_file`
//! and `docx.edit_file`, as `OOXML` in `ooxml`, on every system and
//! with no Office. They take a `path`, declared in the manifest so that the
//! permission gate canonicalizes it and applies the protected folders
//! (ADR-0065), as `xlsx.read_file`, `xlsx.write_file` and
//! `xlsx.write_formula_file` do for an Excel
//! file (ADR-0119), `pptx.read_file` and `pptx.edit_file` for a `PowerPoint`
//! one (ADR-0120); `docx.read` and `docx.edit` take a window name and are never
//! given a path to open. The HUD surface is a follow-up.

// What drives an application is used by the Windows implementations alone:
// the other systems answer « unavailable » before any of it.
#![cfg_attr(
    all(not(windows), not(test)),
    expect(
        dead_code,
        reason = "only the Windows implementations and the tests drive an application"
    )
)]

mod args;
#[cfg(windows)]
mod com;
mod document;
mod edit;
mod error;
mod excel;
mod format;
mod ooxml;
#[cfg(windows)]
mod paths;
mod powerpoint;
mod server;
mod word;

use std::process::ExitCode;

use excel::SystemExcel;
use powerpoint::SystemPowerPoint;
use rmcp::ServiceExt;
use server::OfficeServer;
use word::SystemWord;

/// Starts the `MCP` server on stdin and stdout, and waits for its end.
#[expect(
    clippy::print_stderr,
    reason = "a server on stdio has only its error output to say why it stops"
)]
#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let running = match OfficeServer::new(SystemWord, SystemPowerPoint, SystemExcel)
        .serve(rmcp::transport::stdio())
        .await
    {
        Ok(running) => running,
        Err(error) => {
            eprintln!("office could not start: {error}");
            return ExitCode::FAILURE;
        }
    };
    match running.waiting().await {
        Ok(_reason) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("office ended badly: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{Lang, PermissionReason, PluginManifest, PluginPermission};

    #[test]
    fn the_manifest_declares_the_office_tools_and_its_right() {
        let manifest = PluginManifest::from_toml(include_str!("../jarvis-plugin.toml"))
            .expect("the office manifest is valid");
        assert_eq!(manifest.plugin.id.as_str(), "jarvis.office");
        // The user turns it on: it drives Office and changes the documents.
        assert!(!manifest.plugin.default_enabled);
        assert!(
            manifest
                .plugin
                .permissions
                .contains(&PluginPermission::Office)
        );
        let engine = manifest.engine.expect("an engine surface");
        let tool = |name: &str| {
            engine
                .tools
                .iter()
                .find(|tool| tool.name == name)
                .expect("the tool is declared")
        };
        for name in [
            "office.list_open",
            "docx.read",
            "docx.read_file",
            "pptx.read",
            "xlsx.read",
            "xlsx.read_file",
            "pptx.read_file",
        ] {
            assert!(tool(name).access.reads_only(), "{name}");
        }
        for name in [
            "docx.read",
            "docx.read_file",
            "pptx.read",
            "xlsx.read",
            "xlsx.read_file",
            "pptx.read_file",
        ] {
            assert!(tool(name).untrusted_output, "{name}");
        }
        // The tools that open a file name it by `path`, declared so that the
        // gate canonicalizes it and applies the protected folders; the others
        // take a window name, which no gate could canonicalize (ADR-0065).
        for name in [
            "docx.read_file",
            "docx.edit_file",
            "xlsx.read_file",
            "xlsx.write_file",
            "xlsx.write_formula_file",
            "pptx.read_file",
            "pptx.edit_file",
        ] {
            assert_eq!(tool(name).paths, ["/path"], "{name}");
        }
        for name in [
            "office.list_open",
            "docx.read",
            "docx.edit",
            "pptx.read",
            "pptx.edit",
            "xlsx.read",
            "xlsx.write",
            "xlsx.write_formula",
        ] {
            assert!(tool(name).paths.is_empty(), "{name}");
        }
        for name in [
            "docx.edit",
            "docx.edit_file",
            "pptx.edit",
            "xlsx.write",
            "xlsx.write_file",
            "pptx.edit_file",
        ] {
            assert!(!tool(name).access.reads_only(), "{name}");
            assert_eq!(
                tool(name).confirm,
                Some(PermissionReason::EditDocument),
                "{name}"
            );
        }
    }

    #[test]
    fn excel_write_tools_confirm_formulas_each_time_and_show_cell_then_content() {
        let manifest = PluginManifest::from_toml(include_str!("../jarvis-plugin.toml"))
            .expect("the office manifest is valid");
        let engine = manifest.engine.expect("an engine surface");
        let tool = |name: &str| {
            engine
                .tools
                .iter()
                .find(|tool| tool.name == name)
                .expect("the tool is declared")
        };
        for name in ["xlsx.write_formula", "xlsx.write_formula_file"] {
            assert!(!tool(name).access.reads_only(), "{name}");
            assert_eq!(
                tool(name).confirm,
                Some(PermissionReason::WriteFormula),
                "{name}"
            );
            assert!(tool(name).receipt.is_some(), "{name}");
        }
        for (name, target, content) in [
            ("xlsx.write", "{/document}", "{/value}"),
            ("xlsx.write_formula", "{/document}", "{/formula}"),
            ("xlsx.write_file", "{/path}", "{/value}"),
            ("xlsx.write_formula_file", "{/path}", "{/formula}"),
        ] {
            let summary = tool(name).summary.as_ref().expect("a summary");
            for lang in Lang::ALL {
                let text = summary.get(lang);
                let sheet_cell = text.find("{/sheet}!{/cell}").expect("sheet and cell");
                let place = text.find(target).expect("workbook or path");
                let shown = text.find(content).expect("content");
                assert!(
                    sheet_cell < place && place < shown,
                    "{name} ({lang:?}): {text}"
                );
            }
        }
    }
}
