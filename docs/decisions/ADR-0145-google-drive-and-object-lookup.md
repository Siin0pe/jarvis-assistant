# ADR-0145: Google Drive in the catalogue, and reading a file's title from Google before the card

- Status: Proposed
- Date: 2026-12-24
- Tickets: JAR-587
- Amends [ADR-0007](ADR-0007-permission-gate-and-tool-inputs.md): one narrow read-only lookup for the card itself may run without a card when the lookup tool is set to « Demander »

## Context

Google publishes a managed MCP server for Google Drive (`https://drivemcp.googleapis.com/mcp/v1`) beside Calendar and Gmail ([ADR-0104](ADR-0104-connection-catalogue.md), [ADR-0121](ADR-0121-google-client-of-jarvis.md), [ADR-0122](ADR-0122-mail-sent-after-a-card.md)). Unlike Gmail's `send_message`, whose arguments carry the recipients, subject and body, Drive's `copy_file`, `update_file`, `share_file` and `trash_file` name the target file only by its opaque `fileId`.

A confirmation card showing a raw `fileId` does not tell the user which file is about to be shared, renamed or trashed. Reading the title from earlier tool results in the turn (`agent/tool_ids.rs`, [ADR-0112](ADR-0112-ids-come-from-a-tool.md)) is unsafe here: a file read earlier in the turn is untrusted text that could contain a forged listing line naming a decoy file, and a `fileId` pasted directly by the user in a link has no prior tool result at all.

## Decision

1. **Google Drive enters the catalogue after Gmail, linked separately** (`CatalogueId::GoogleDrive`, `https://drivemcp.googleapis.com/mcp/v1`), signed in to with Jarvis's Google client (ADR-0121) and asking only two scopes: `drive.readonly` and `drive.file`. Full `drive` is not asked: Jarvis can read every file in Drive, and can only rename, share or trash files it created itself.
2. **Nine tools out of eighteen are offered** (`Offered`): `search_files`, `list_recent_files`, `get_file_metadata`, `read_file_content`, `create_file`, `copy_file`, `update_file`, `share_file` and `trash_file`. Their arguments are narrowed to what the card can show (`parentId`, `permissionId`, `chatSpaceId`, `base64Content` and the other omitted arguments go through `without`, and a call using one runs nothing). Public link sharing is not offered.
3. **Sharing and trashing ask every time** (`PermissionReason::OnlineIrreversible`): `share` and `trash` join `IRREVERSIBLE` in `connections/policy.rs`, covering Drive's `share_file` and `trash_file` as well as Gmail's `trash_message` and `trash_thread`. « Toujours » never covers them.
4. **The permission gate reads the file's real title from Google before showing the card** (`ObjectReader` port in `jarvis-core`: `ToolRegistry` gives the step's session, taken once for its refusal, name and card; `McpSession` in `jarvis-protocol`, `RmcpSession` in `jarvis-plugins`):
   - It runs in `PermissionGate::review`, after `assess`, only for kept steps that need a card (`needs_validation`). A tool set to « Jamais » is already refused and makes no call to Google; a tool set to « Toujours » opens no card and makes no lookup.
   - For Google Drive (`copy_file`, `update_file`, `share_file`, `trash_file`), `RmcpSession::object` calls `get_file_metadata` with `fileId` on the already-linked session and extracts only `structuredContent.title` (never free text).
   - **Exception to ADR-0007 (« No call can skip the gate »)**: if the user set `get_file_metadata` to « Jamais », no lookup is sent and the step is refused. If `get_file_metadata` is at « Demander » (its default), the lookup still runs without opening a card: it reads only a title on an account the user already linked, solely to populate the card, and never hands any data to the model.
   - **Fail closed**: if the lookup returns `CallObject::Unknown`, fails, is cancelled, or passes `TOOL_TIMEOUT` (with no lock held), the step is refused with no card and the model is told why.
5. **One clear card sentence per Drive change tool** (`jarvis-plugins`' `connection/google/cards/drive.rs`): `create_file` shows the title and text; `copy_file` names the source file and optional new title; `update_file` names the file, new name, description and starred state; `share_file` names the file, recipient e-mail address and role in plain words (`lire`, `commenter`, `modifier` / `view`, `comment`, `edit`), failing closed if recipient or role is missing; `trash_file` names the file. Raw `fileId` is never shown.
6. **The adapter words the cards and owns their refusals** (JAR-723). Each registered Google server carries, beside its lookup, the functions that refuse a call and word its card (`McpSession::refusal` and `card`, no default): a title, and a detail that is absent, a text, or « every argument », which the gate writes. A refusal holds whether a card asks or not (Sheets, Docs, Slides) or only before a card (Drive). The gate keeps the order, « Jamais », the timeout, and takes a card from a connection alone, since it trusts that text. So `create_file` is worded for Drive alone; another server's shows every argument. The messages are in `jarvis-plugins`' catalogues ([ADR-0175](ADR-0175-i18n-catalogues-and-language-tables.md)). The card of a sending stays in the core: it serves every connection, the plugins' mails and the receipts.

## Consequences

- `PROTOCOL_VERSION` is 59: `CatalogueId::GoogleDrive`, `ConnectionReading::Files`, and `ConnectionChange::{CreateFiles, UpdateFiles, ShareFiles, TrashFiles}` are added.
- Google Docs, Sheets and Slides (JAR-588 to JAR-590) reuse `ObjectLookup`, `McpSession::object` and `ObjectReader` directly, each with its cards in `connection/google/cards/`.
- Existing Agenda and Gmail connections are unchanged; Gmail trash now asks every time instead of silently failing when set to « Toujours » behind Google's elicitation.
- No release ships with Google Drive enabled until Google Drive API and Drive MCP API are enabled in Jarvis's Google Cloud project and `drive.readonly` + `drive.file` are added to verification (JAR-504).

## Sources

- [Google Workspace MCP servers](https://developers.google.com/workspace/guides/configure-mcp-servers)
- [Google Workspace MCP server tools](https://developers.google.com/workspace/guides/mcp-server-tools)
- [Google Drive API scopes](https://developers.google.com/workspace/drive/api/guides/api-specific-auth)
- [Google Workspace MCP elicitation](https://developers.google.com/workspace/guides/mcp-elicitation)
