# ADR-0119: An Excel file is changed one cell at a time, without a spreadsheet library

- Status: Proposed
- Date: 2026-12-22
- Ticket: JAR-481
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

- Two tools, as for Word: `xlsx.read_file` (read-only, untrusted output) and `xlsx.write_file`
  (one cell, asks on a card, `edit_document`), with `paths = ["/path"]`. They never fall back to
  COM, nor the COM tools to a file.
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
