# ADR-0146: Google Sheets with the `spreadsheets` right alone and simple tools

- Status: Proposed
- Date: 2026-12-25
- Tickets: JAR-589
- Amends [ADR-0121](ADR-0121-google-client-of-jarvis.md): a server may ask fewer rights than Google lists for its tools

## Context

Google publishes a managed MCP server for Google Sheets (`https://sheetsmcp.googleapis.com/mcp/v1`). For its tools Google lists the `spreadsheets` right, and also `drive.readonly` and `drive.file` ([configure-mcp-servers](https://developers.google.com/workspace/guides/configure-mcp-servers)). [ADR-0121](ADR-0121-google-client-of-jarvis.md) asks the rights Google lists for a server's tools.

One of its write tools, `update_spreadsheet`, takes a list of dozens of operations that no card could show ([ADR-0122](ADR-0122-mail-sent-after-a-card.md)). The simple ones name a spreadsheet by its id only, and a formula can call an address on the internet.

## Decision

1. **Sheets asks `spreadsheets` alone.** The Drive rights would open every file of the user for one service. If a real account shows Google requires them, they are added and the rights screen says so.
2. **Six tools are offered**: `get_spreadsheet`, `get_values`, `append_values`, `update_values`, `update_formulas`, `batch_clear_values`. `update_spreadsheet`, `insert_dimension` and `copy_sheet_to_another_spreadsheet` are left out, as is any tool Google adds later. `get_spreadsheet` is offered without the arguments that would return cells, so a large sheet is read by range.
3. **The card of a change names the spreadsheet**, its title read with `get_spreadsheet` (`fields: ["properties.title"]`) through the lookup of [ADR-0145](ADR-0145-google-drive-and-object-lookup.md), with the same rules: no title, no step. It shows the range and every cell written, one row per line (`jarvis-plugins`' `connection/google/cards/sheets.rs`, ADR-0145 point 6). The arguments are parsed into types; a call it cannot show whole is refused, one whose text reorders the line or holds invisible characters included (the joiners and variation selectors of emoji pass).
4. **Clearing cells and writing formulas are asked each time** (`clear` and `formula` join `IRREVERSIBLE`). `append_values` and `update_values` refuse an empty value and a value Sheets could read as a formula (`=`, or `+` or `-` before letters, which may name a cell, a range or a function), before any card and even where « Toujours » opens none: otherwise the other two tools' approval is bypassed.

## Consequences

- `PROTOCOL_VERSION` moves: `CatalogueId::GoogleSheets`, `ConnectionReading::Spreadsheets`, and `ConnectionChange::{AppendRows, WriteCells, WriteFormulas, ClearCells}`.
- A connection's tool whose name holds `clear` or `formula` is asked each time, whatever its server.
- A literal text that starts with `=`, or with `+` or `-` and holds letters (« - Loyer »), cannot be written by the simple tools.
- No release ships with Google Sheets enabled until the Sheets API and the Sheets MCP API are enabled in Jarvis's Google Cloud project and `spreadsheets` is added to verification (JAR-504).
- Not tried with a real account: where the title is in `get_spreadsheet`'s answer, and whether `spreadsheets` alone is enough.

## Sources

- [Google Workspace MCP servers](https://developers.google.com/workspace/guides/configure-mcp-servers)
- [Google Sheets API scopes](https://developers.google.com/workspace/sheets/api/scopes)
- [ValueInputOption](https://developers.google.com/workspace/sheets/api/reference/rest/v4/ValueInputOption)
