# ADR-0148: Google Docs and Google Slides in the catalogue, and translated actions for compound write tools

- Status: Proposed
- Date: 2026-12-25
- Tickets: JAR-588, JAR-590
- Amends [ADR-0121](ADR-0121-google-client-of-jarvis.md): a server may ask fewer rights than Google lists for its tools (same rule as [ADR-0146](ADR-0146-google-sheets-rights-and-simple-tools.md))

## Context

Google publishes a managed MCP server for Google Docs (`https://docsmcp.googleapis.com/mcp/v1`). It exposes only two tools: `read_doc` and `update_doc` ([mcp-server-tools](https://developers.google.com/workspace/guides/mcp-server-tools)). `update_doc` forwards `documents.batchUpdate`, accepting dozens of request types (formatting, tables, headers, images, suggestions, comments) in a raw `requests` list.

Exposing `update_doc` directly fails two rules: a small local model struggles to write valid `batchUpdate` payloads, and no confirmation card could honestly display arbitrary operations ([ADR-0122](ADR-0122-mail-sent-after-a-card.md)). Google Slides (`update_presentation`, JAR-590) has the exact same shape.

## Decision

1. **Translated actions live in `Offered` and run in `RmcpSession` right before sending.**
   - `Offered` carries a static slice of `Translated` actions (`name`, `description`, `target`, required string `parameters`, and a pure `translate` function).
   - When `Offered::apply` filters `tools/list`, any tool targeted by a `Translated` action (`update_doc`) is never offered; each `Translated` action is offered as a closed JSON Schema object only when the server actually advertises its target.
   - The model, the permission gate and the confirmation card see only the narrow action and its plain arguments. Right before `tools/call`, `RmcpSession::call` translates the arguments into the target tool's request; a direct call to the hidden target is refused at the session boundary as well.
   - Google's MCP form elicitation approval (`approval::answers`) still reads the original `ToolCall::decision`, so a « oui » on Jarvis's card answers Google's approval once for the translated call, and a form Google asks for a call with no card is left unanswered.
2. **Google Docs enters the catalogue after Google Sheets, asking `documents` alone.**
   - `CatalogueId::GoogleDocs` (`https://docsmcp.googleapis.com/mcp/v1`), signed in with Jarvis's Google client, requests only `https://www.googleapis.com/auth/documents`. Drive scopes (`drive.readonly`, `drive.file`) are not asked, for the same reason as [ADR-0146](ADR-0146-google-sheets-rights-and-simple-tools.md): if a real account shows Google requires them, they are added and shown on the rights screen.
3. **Three tools are offered**:
   - `read_doc` (reworded, `commentsIncluded` and `suggestionsViewMode` omitted: a suggested text is not in the document, and a replacement built on it would miss), and no tool Google adds later (`Kept::Reworded`).
   - `append_to_doc (documentId, text)` → `update_doc` with one `insertText` request using `endOfSegmentLocation: { segmentId: "" }` (end of the main body of the first tab, which the card says; `replaceAllText` changes every tab).
   - `replace_in_doc (documentId, find, replace)` → `update_doc` with one `replaceAllText` request using `containsText: { text: find, matchCase: true }` (case-sensitive literal match, no `searchByRegex`) and `replaceText: replace`.
4. **The card of each change names the document and shows every character written** (`jarvis-plugins`' `connection/google/cards/docs.rs` and `slides.rs`, [ADR-0145](ADR-0145-google-drive-and-object-lookup.md) point 6).
   - Before showing the card, the gate reads the document's title through `ObjectReader` ([ADR-0145](ADR-0145-google-drive-and-object-lookup.md)) by calling `read_doc` with `documentId` and keeping only `structuredContent.content.title` (never free text). Without a title, or if `read_doc` is set to « Jamais », the step is refused with no card.
   - `replace_in_doc` is asked each time (`replace` joins the words of `connections/policy.rs`): one call can change or empty a whole document, so « Toujours » and the rules do not cover it. `append_to_doc` only adds, and can be set to « Toujours », like the simple writes of Drive and Sheets: it then runs with no card, its arguments still checked.
   - Replacing explicitly states on the card that every occurrence changes. Arguments are parsed once for the card and the translation (`jarvis_protocol::connection::docs`), with `deny_unknown_fields`; a blank `text`, `find` or non-empty `replace` would show as nothing and is refused. Texts holding disallowed control, line-reordering or invisible characters are refused before any lookup (newlines, tabs, emoji joiners and variation selectors pass).

5. **Google Slides follows (JAR-590), asking `presentations` alone**, under the same rules.
   - Offered: `read_presentation` (`fields` kept, so a long presentation can be listed by its slides' ids), `read_slide_page`, and two actions backed by `update_presentation`. `read_slide_page_thumbnail` answers an image's address and is left out.
   - `replace_in_slides (presentationId, find, replace)` → one `replaceAllText` with `matchCase: true`, asked each time; the card says every occurrence changes and that case counts.
   - `add_slide (presentationId, title, text)` → one call holding `createSlide` (`TITLE_AND_BODY`, `placeholderIdMappings` with two new object ids) then an `insertText` into each, so Google applies all or none.
   - The title is read by `read_presentation` with `fields: ["title"]` at `structuredContent.content.title`.
   - A `title` or a `find` of several lines is refused, `find` in Docs too: it could pass on the card for the text that follows it. A `title` with a tab or repeated spaces is refused for the same reason: the card wraps them.
   - A text made only of hidden characters is refused, in Docs too.

## Consequences

- `PROTOCOL_VERSION` is 62: `CatalogueId::GoogleDocs`, `ConnectionReading::Documents`, and `ConnectionChange::{AppendToDocuments, ReplaceInDocuments}` are added.
- `PROTOCOL_VERSION` is 66 with Google Slides: `CatalogueId::GoogleSlides`, `ConnectionReading::Presentations`, and `ConnectionChange::{ReplaceInPresentations, AddSlides}`.
- No release ships with Google Slides until `slides.googleapis.com` and `slidesmcp.googleapis.com` are enabled and `presentations` (sensitive) is added to OAuth verification (JAR-504). Not tried with a real account: where the title is read, that `presentations` alone is enough, that every theme has `TITLE_AND_BODY`, and whether a replacement reaches speaker notes and layouts.
- Formatting, tables, images, comments, suggestions, multiple tabs and empty document creation remain out of scope (document creation goes through Google Drive).
- No release ships with Google Docs enabled until the Google Docs API (`docs.googleapis.com`) and the Docs MCP API (`docsmcp.googleapis.com`) are enabled in Jarvis's Google Cloud project and `documents` (sensitive) is added to OAuth verification (JAR-504).
- Not tried with a real account: that `read_doc` returns the title at `structuredContent.content.title`, that `documents` alone is enough, and how Google answers `insertText` with `endOfSegmentLocation: { segmentId: "" }` and `replaceAllText` through `update_doc`.

## Sources

- [Google Workspace MCP servers](https://developers.google.com/workspace/guides/configure-mcp-servers)
- [Google Workspace MCP server tools](https://developers.google.com/workspace/guides/mcp-server-tools)
- [Google Docs API scopes](https://developers.google.com/workspace/docs/api/auth)
- [Google Slides API scopes](https://developers.google.com/workspace/slides/api/scopes)
- [Google Slides API `presentations.batchUpdate` requests](https://developers.google.com/workspace/slides/api/reference/rest/v1/presentations/request)
- [Google Docs API `documents.batchUpdate` requests](https://developers.google.com/workspace/docs/api/reference/rest/v1/documents/request)
