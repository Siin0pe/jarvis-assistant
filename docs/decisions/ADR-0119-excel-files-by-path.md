# ADR-0119: An Excel file is changed one cell at a time, without a spreadsheet library

- Status: Proposed; which value is a number superseded by [ADR-0214](ADR-0214-office-values-and-changes-typed.md)
- Date: 2026-12-22
- Tickets: JAR-481, JAR-665
- Extends: [ADR-0065](ADR-0065-office-files-by-path.md)

## Context

Jarvis reached an Excel workbook only when it was open in Excel, on Windows. ADR-0065 gave Word a
second way, on the file itself, on every system and with no Office, and left Excel out.

The question was who writes the file. A trial changed one cell of a workbook that held data bars,
icons, sparklines, a chart, a table, a note, a text box and a list:

| Way | Parts rewritten | Lost |
|---|---|---|
| `umya-spreadsheet` 3, the most used crate that reads, changes and writes | 16 of 17 | data bars, sparklines, part of the icon sets |
| `jarvis-ooxml`, the part that changes alone | 2 of 17 | nothing |

`rust_xlsxwriter` makes new workbooks and does not open one.

## Decision

- Three tools on files, as for open workbooks: `xlsx.read_file` (read-only, untrusted output),
  `xlsx.write_file` (one cell's text or number, asks on a card, `edit_document`) and
  `xlsx.write_formula_file` (one cell's formula, asked each time, `write_formula`), each with
  `paths = ["/path"]`. Open workbooks split `xlsx.write` (`edit_document`) and
  `xlsx.write_formula` (`write_formula`) the same way. They never fall back to COM, nor the COM
  tools to a file.
- **Formulas are asked each time (`PermissionReason::WriteFormula`, `PROTOCOL_VERSION` 89).**
  A formula can reach the network (`WEBSERVICE`), so `write_formula` is `this_time_only` and does
  not stay on the computer (no « Toujours », no spoken « oui » after untrusted text, like
  [ADR-0146](ADR-0146-google-sheets-rights-and-simple-tools.md)). `xlsx.write` and
  `xlsx.write_file` refuse any `value` starting with `=`. In open Excel (`COM`), non-empty text is
  sent to `Value2` preceded by a leading apostrophe so Excel keeps it as text without changing the
  cell's number format; a value becomes a number only as a plain decimal without a leading zero or
  `+` and at most 15 digits (so « 0612 » and « +33 » stay text). The confirmation card shows the
  sheet, cell, workbook or path, then the value or formula; control, reading-order and invisible
  characters (emoji joiners and variation selectors aside) are refused.
- **`calamine` reads.** It has no bound on a part's size, so each XML part is first read through
  the 64 MiB bound of `jarvis-ooxml`.
- **`jarvis-ooxml` writes**: the sheet's part, `calcPr` in `xl/workbook.xml`, and the other sheets
  that hold a formula. A new cell takes
  the style of its row or its column. A text goes in the cell (`inlineStr`), so the shared strings
  are not touched.
- **No formula is computed, and no old result is left.** A change drops the results of every
  formula of the workbook, so the spreadsheet that opens it computes them. `fullCalcOnLoad` alone
  is not enough: tried with LibreOffice 26.8.3, which showed the old total. Until then
  `xlsx.read_file` answers a formula, never a result.
- `calcChain.xml` goes with the links to it: Excel calls a workbook damaged when it lists a cell
  with no formula, and writes it again.
- Refused, because the change would not show or Excel would repair the file: a protected sheet, a
  cell under a merge, a table's header, and a formula shared with or spread over other cells.

## Considered and rejected

- **A general data engine** (Polars, DuckDB): made to analyse large tables, not to change a cell of
  a user's file.
- **Computing the formulas**: a second engine would disagree with Excel on some of them.

## Consequences

- A program that shows a workbook without computing it, such as a mail preview, shows no total until
  a spreadsheet has saved the file.
- Linux has Excel files; Windows has them without Excel.
- A formula takes English names and commas, as the file holds it. A function newer than Excel 2010
  needs its `_xlfn.` prefix, which the model may not give: Excel then shows `#NAME?`.
- A workbook open in Excel cannot be replaced on Windows, and the refusal says so. On Linux, one
  open in LibreOffice is replaced under it.
- One cell per call. `.xls` and `.ods` are not covered. PowerPoint has its own decision,
  [ADR-0120](ADR-0120-powerpoint-files-by-path.md).
