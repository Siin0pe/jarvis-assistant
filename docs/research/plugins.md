# Plugins (JAR-23 to JAR-34)

Plugins are built in and reached over MCP ([ADR-0004](../decisions/ADR-0004-built-in-plugins-as-mcp-servers.md)). Tool calls follow [ADR-0007](../decisions/ADR-0007-permission-gate-and-tool-inputs.md).

## JAR-24 · jarvis.websearch

Search provider: open point of the spec ("Brave or a free alternative").

- **Brave Search API**: prepaid credits; the page says "Up to $20 in free calls every month". To prototype: the exact price per request is not verified. [brave.com/search/api](https://brave.com/search/api/)
- **Tavily**: 1,000 free API credits per month, no card; official remote MCP server at `https://mcp.tavily.com/mcp/`. [docs.tavily.com](https://docs.tavily.com/)
- **SearXNG**: self-hosted and free, no service guarantee.
- Lead: one provider interface, key in the credential store.

## JAR-25 · jarvis.files: screen capture

- Confirmed: [`xcap`](https://github.com/nashaofu/xcap): `monitor.capture_region(x, y, w, h)`, window capture on Windows 8.1+; minimized windows are skipped. Caution: docs.rs fails to build recent versions: read the README.
- Confirmed: Analysis goes to the model's vision projector (spec §6.3), so no OCR is needed. For reference: `Windows.Media.Ocr` requires package identity (MSIX), which an NSIS-installed app does not have ([Microsoft](https://learn.microsoft.com/en-us/uwp/api/windows.media.ocr)).
- To prototype: Image size and resolution sent to the model: to tune for latency.

## JAR-26 to JAR-28 · jarvis.office

The spec imposes COM through the `windows` crate when Office is available, and direct OOXML editing (`zip` + `quick-xml`) for closed files without Office (§6.4.1).

- Confirmed: [`wincom`](https://docs.rs/wincom): thin `IDispatch` late-binding wrapper; `ComObject` is `!Send`/`!Sync`, every thread must call `CoInitialize`. Use a dedicated STA thread, with or without this crate.
- Caution: [`rs-word`](https://github.com/mwmi/rs-word) has no stars and no license, and is only tested on WPS, never on Microsoft Word. Read it for ideas (STA worker, revisions API), do not depend on it.
- To prototype: Track changes through the Word object model (`Document.TrackRevisions`, `Revisions`) against real Word.
- To prototype: Rendering a page or slide to an image for the model to check (`office.render`).
- To prototype: Office version of the target user (Microsoft 365, 2021…): spec open point.

## JAR-29 and JAR-30 · jarvis.mail

The spec's default is Outlook for Windows through COM, using the accounts already set up in Outlook. Without Outlook: IMAP to read and file (`async-imap`), SMTP to send (`lettre`), credentials in the Windows Credential Manager (§6.4.2).

- Confirmed: [`async-imap`](https://github.com/chatmail/async-imap) has a `gmail_oauth2` example (OAUTH2 login).
- To prototype: **IMAP sign-in for Gmail and Outlook.com**: OAuth, or app passwords if still accepted. If OAuth: Jarvis can run the whole flow (browser consent, local redirect as in [RFC 8252](https://www.rfc-editor.org/rfc/rfc8252), token in the credential store, refresh); the user only signs in and approves. Check Google's limits for apps in testing mode.
- To prototype: Whether Jarvis could hold the mail password itself: open question. Risks: an injected instruction could leak or misuse it; Google and Microsoft block automated logins and require 2FA.
- To prototype: `lettre` OAuth2 support for SMTP.
- To prototype: Which mailbox the target user has (Outlook for Windows, Microsoft 365, Gmail): spec open point. The "new Outlook" for Windows may not be drivable through COM: to check in Microsoft's docs.

## JAR-31 · jarvis.agenda

The spec's default is the Outlook calendar through COM, else CalDAV or `.ics` files (§6.4.3).

- To prototype: Crates for CalDAV and `.ics`: not researched yet.

## JAR-32 · jarvis.writing

- To prototype: Reading the selection through the clipboard and pasting the result back in any application: restoring the user's previous clipboard content, and apps that block synthetic paste.

## JAR-33 and JAR-34 · jarvis.study

- Confirmed: [`sillstone-pdf`](https://docs.rs/sillstone-pdf) 0.4.1: page by page (`Document::open`, `pages`, `page_text`), Apache-2.0, MSRV 1.85, and no registry dependency but its own `sillstone-digest` and `sillstone-inflate` (Apache-2.0). It refuses an encrypted PDF and a page whose font or filter it cannot decode instead of guessing.
- Rejected: `pdf-extract` 0.12.1 would extract more layouts, but its `postscript` 0.14 says `Apache-2.0/MIT` and its `euclid` 0.20 `MIT / Apache-2.0`, neither a valid SPDX expression: `cargo deny` refuses them, and no exception is added for them.
- Rejected: `pdf_oxide` 0.3.78 is large and requires `chrono`, whose advisory the repository avoids.
- To prototype: Page images for diagrams sent to the vision model: not built; `study.read_course` returns text only.
- Word `.docx` and PowerPoint `.pptx` are read as OOXML through `jarvis-ooxml` (the office plugin's package and XML tree, moved to a crate in JAR-33).
- Confirmed: JAR-34's oral quiz keeps its state in the plugin: at most 16 quizzes (`MAX_QUIZZES`), each at most 10 questions (`MAX_QUESTIONS`, the spec's quiz), a question at most 300 characters, its expected answer and its explanation at most 200; a new quiz past the bound evicts the least recently used one. No storage crate and no new dependency (`parking_lot` was already a workspace dependency).
- Confirmed: `study.write_exercises` writes the exercises and their correction as two files of the same format; the correction's path is derived from the exercises' (`<name>-corrige.<extension>`), so the tool declares one path and the gate checks the folder both files are written in.
- Rejected: rendering the sheet's HTML to PDF with a library. The Rust crates that convert HTML to PDF start a headless Chrome or `wkhtmltopdf`, except [`ironpress`](https://docs.rs/ironpress) 1.7 (MIT, MSRV 1.88), which pins `lightningcss` `=1.0.0-alpha.71`, a pre-release ADR-0008 refuses. The plugin prints its own layout with `lopdf` and the standard PDF fonts ([ADR-0096](../decisions/ADR-0096-study-documents-laid-out-by-the-plugin.md)).
- Confirmed: the standard fonts' widths come from Adobe's AFM files of the 14 standard fonts, as Apache PDFBox ships them (`pdfbox/src/main/resources/org/apache/pdfbox/resources/afm/`), each glyph at its `WinAnsiEncoding` code (ISO 32000-1 Annex D, `lopdf`'s `WIN_ANSI_ENCODING`).
- Confirmed: [`open`](https://docs.rs/open) 5.4.5 (MIT, MSRV 1.62) opens a written document: on Windows PowerShell's `Invoke-Item -LiteralPath` with the path in an environment variable, then `explorer.exe`; `xdg-open` and its kin on Linux; `that_detached` waits 250 ms for a launcher's failure and no more.
