# The catalogue of connections: Google Agenda, Gmail, Outlook (JAR-394)

Checked on 2026-12-14 against the publishers' pages and the servers' code. Research behind [ADR-0104](../decisions/ADR-0104-connection-catalogue.md); the built catalogue is described in [architecture/plugins.md](../architecture/plugins.md).

## Google's MCP servers

| | Google Agenda | Gmail | Google Drive |
|---|---|---|---|
| Endpoint, every tool | `https://calendarmcp.googleapis.com/mcp/v1` | `https://gmailmcp.googleapis.com/mcp/v1` | `https://drivemcp.googleapis.com/mcp/v1` |
| Endpoint, no form elicitation | `https://calendarmcp.googleapis.com/mcp/v1self` | `https://gmailmcp.googleapis.com/mcp/v1self` | `https://drivemcp.googleapis.com/mcp/v1self` |
| Read tools | `get_event`, `list_calendars`, `list_events`, `search_events`, `suggest_time` | `get_message`, `get_thread`, `search_threads`, `get_draft`, `list_drafts`, `list_labels`, `list_filters` | `search_files`, `list_recent_files`, `get_file_metadata`, `read_file_content` (offered; shared drives, permissions and revisions omitted) |
| Change tools on `/mcp/v1self` | `create_event`, `update_event`, `respond_to_event` | `create_draft`, `update_draft`, the label tools, `create_filter`, the spam tools, the trash tools | `create_file`, `copy_file`, `update_file`, `trash_file` (offered; downloads, uploads, comments and access requests omitted) |
| Only on `/mcp/v1` | `delete_event` | `send_message`, `reply`, `forward`, `apply_sensitive_message_label`, `apply_sensitive_thread_label` | `share_file` |
| APIs to enable | `calendar-json.googleapis.com`, `calendarmcp.googleapis.com` | `gmail.googleapis.com`, `gmailmcp.googleapis.com` | `drive.googleapis.com`, `drivemcp.googleapis.com` |

- Confirmed: generally available since 2026-11-24 ([Workspace Updates](https://workspaceupdates.googleblog.com/2026/11/mcp-servers-cli-standardized-usage-tiers-now-available.html)). The tools and the two endpoints are on [mcp-server-tools](https://developers.google.com/workspace/guides/mcp-server-tools). `/mcp/v1self` is the « fallback self-mode toolset endpoint for MCP hosts and clients that don't support form elicitation », which « omits tools that always require interactive approval under default policy ». Gmail on that endpoint can write a draft but never send it. The catalogue uses `/mcp/v1` since [ADR-0122](../decisions/ADR-0122-mail-sent-after-a-card.md).
- Confirmed on 2026-12-22 against both servers: `server/discover` answers and lists 2026-07-28, the version whose `input_required` carries the approval ([mcp-elicitation](https://developers.google.com/workspace/guides/mcp-elicitation)). Its choices are `ALLOW_ONCE`, `DENY_ONCE` and lasting ones; a mail to one's own address, a draft and reads on a personal account ask none.
- Confirmed: Google publishes RFC 9728 protected resource metadata at `/.well-known/oauth-protected-resource/mcp/v1`, naming `https://accounts.google.com/`.
- Confirmed: no Dynamic Client Registration. « Google's OAuth 2.0 server doesn't expose an RFC 7591 Dynamic Client Registration endpoint » ([configure-mcp-servers](https://developers.google.com/workspace/guides/configure-mcp-servers)). Google's authorization server metadata has no `registration_endpoint` and no `client_id_metadata_document_supported`. The token endpoint takes `client_secret_post` or `client_secret_basic`. A client therefore signs in with a client id and secret created in a Google Cloud project.
- Confirmed on 2026-12-22 against both servers: Google answers `initialize` and `tools/list` without a token with 200, not 401, so a client cannot wait for a 401 to sign in. The protected resource metadata names the issuer `https://accounts.google.com/` with a trailing slash, while the authorization server says `https://accounts.google.com`: a strict issuer check refuses it, rmcp 3.12.1's accepts it ([1mcp-app/agent#772](https://github.com/1mcp-app/agent/issues/772)). A refresh token comes only with `access_type=offline` or the `offline_access` scope.
- Not confirmed: whether a personal `@gmail.com` account is supported. No Google page says so either way. Personal mode works for any Google account ([support.google.com/cloud/answer/15544987](https://support.google.com/cloud/answer/15544987)).

## Google Sheets

Read on 2026-12-25 from `tools/list` on `https://sheetsmcp.googleapis.com/mcp/v1` ([ADR-0146](../decisions/ADR-0146-google-sheets-rights-and-simple-tools.md)).

- Offered: `get_spreadsheet`, `get_values` (read); `append_values`, `update_values`, `update_formulas`, `batch_clear_values` (change). Left out: `update_spreadsheet`, `insert_dimension`, `copy_sheet_to_another_spreadsheet`.
- APIs to enable: `sheets.googleapis.com`, `sheetsmcp.googleapis.com`.
- Not confirmed, no account tried them: that the title is at `content.properties.title` of `get_spreadsheet`'s structured answer (its output schema declares `content`), that `spreadsheets` alone is enough (Google also lists `drive.readonly` and `drive.file`), and how `append_values` and `update_values` read a text (as typed or as is).

## Google Docs

Read on 2026-12-24 from `tools/list` on `https://docsmcp.googleapis.com/mcp/v1` ([ADR-0148](../decisions/ADR-0148-google-docs-and-translated-actions.md)).

- Offered: `read_doc` (read, without `commentsIncluded`); `append_to_doc` and `replace_in_doc` (translated actions backed by `update_doc`). Left out: `update_doc` directly.
- APIs to enable: `docs.googleapis.com`, `docsmcp.googleapis.com`.
- Not confirmed, no account tried them: that the title is at `content.title` of `read_doc`'s structured answer (`ReadDocResponse` declares `content`), that `documents` alone is enough (Google also lists `drive.readonly` and `drive.file`), and how `update_doc` answers `insertText` (`endOfSegmentLocation: { segmentId: "" }`) and `replaceAllText` (`matchCase: true`).

## Google Slides

Read on 2026-12-24 from `tools/list` on `https://slidesmcp.googleapis.com/mcp/v1`, and on 2026-12-25 from the tool reference ([read_presentation](https://developers.google.com/workspace/slides/api/reference/mcp/tools_list/read_presentation), [read_slide_page](https://developers.google.com/workspace/slides/api/reference/mcp/tools_list/read_slide_page)) ([ADR-0148](../decisions/ADR-0148-google-docs-and-translated-actions.md)).

- Offered: `read_presentation` and `read_slide_page` (read, without `commentsIncluded`; `read_slide_page` also without `fields`); `replace_in_slides` and `add_slide` (translated actions backed by `update_presentation`). Left out: `update_presentation` directly, and `read_slide_page_thumbnail`, which answers an image's address.
- APIs to enable: `slides.googleapis.com`, `slidesmcp.googleapis.com`.
- Not confirmed, no account tried them: that the title is at `content.title` of `read_presentation`'s structured answer (the reference documents no field inside `content`), that `presentations` alone is enough (Google also lists `drive.readonly` and `drive.file`), that every theme has the `TITLE_AND_BODY` layout, and whether `replaceAllText` also changes speaker notes and layouts.

## Scopes and Google's verification

| Scope | Class ([Gmail scopes](https://developers.google.com/workspace/gmail/api/auth/scopes)) |
|---|---|
| `gmail.readonly`, `gmail.modify`, `gmail.compose`, `https://mail.google.com/` | Restricted |
| `gmail.send` | Sensitive |
| `gmail.labels` | Non-sensitive |
| Agenda scopes (`calendar.events`, `calendar.events.readonly`, `calendar.calendarlist.readonly`, `calendar.events.freebusy`) | Not labelled on [Calendar's page](https://developers.google.com/workspace/calendar/api/auth). The [sensitive scope page](https://developers.google.com/identity/protocols/oauth2/production-readiness/sensitive-scope-verification) gives « reading events stored in Google Calendar » as a sensitive example; none is listed as restricted. |
| `drive.readonly`, `drive` ([Drive scopes](https://developers.google.com/workspace/drive/api/guides/api-specific-auth)) | Restricted (`drive` is not asked by Jarvis, [ADR-0145](../decisions/ADR-0145-google-drive-and-object-lookup.md)) |
| `drive.file` ([Drive scopes](https://developers.google.com/workspace/drive/api/guides/api-specific-auth)) | Non-sensitive: only creates new files and modifies files created or opened with the app |
| `spreadsheets` ([Sheets scopes](https://developers.google.com/workspace/sheets/api/scopes)) | Sensitive |
| `documents` ([Docs scopes](https://developers.google.com/workspace/docs/api/auth)) | Sensitive |
| `presentations` ([Slides scopes](https://developers.google.com/workspace/slides/api/scopes)) | Sensitive |

- Confirmed: reading Gmail is restricted. A project that offers it to any user needs restricted scope verification: brand verification (a public home page, a privacy policy on the same domain, domains verified in Search Console), a demo video and a reason for each scope. It is verified again every year ([restricted-scope-verification](https://developers.google.com/identity/protocols/oauth2/production-readiness/restricted-scope-verification), [answer 13463073](https://support.google.com/cloud/answer/13463073)). On top of that, « every app that requests access to Google users' restricted data and has the ability to access data from or through a third-party server » passes a CASA security assessment by an assessor Google approves, at least every 12 months. Sensitive scope verification « can take up to 10 days »; the restricted one « several weeks ».
- Caution: the assessor's fee is not on Google's current pages. An older Google page gives « $500 to $4,500 USD » ([developers.google.com/health/app-verification](https://developers.google.com/health/app-verification)).
- Confirmed, the ways around verification ([answer 13464323](https://support.google.com/cloud/answer/13464323), [answer 15549945](https://support.google.com/cloud/answer/15549945)):
  - **Personal mode**: only the account that created the project signs in. No verification and no unverified app screen; « not subject to the OAuth user cap or 7-day test user token expiration ». The choice cannot be undone: such a project never becomes External or Internal.
  - **Testing**: up to 100 named test users, each signing in again every 7 days.
  - **Unverified in production**: 100 users over the project's whole life, behind the unverified app screen.
  - **Internal**: a Workspace organisation's own accounts only.
- Consequence: when the user creates their own project in Personal mode, Jarvis signs in to Gmail and Agenda with no verification by Google, and each user's quota is their own. A single Jarvis project for every user needs the restricted verification and the yearly assessment, and shares one quota.

## Quotas

- Confirmed ([Gmail quotas](https://developers.google.com/workspace/gmail/api/guides/quotas), [Calendar quotas](https://developers.google.com/workspace/calendar/api/guides/quota)): « a Standard Tier limit of 5,000 requests per day, per project, per product », reset at midnight Pacific time. `list_drafts` and `search_threads` each count as 10 requests. A server past its per-minute quota answers `429 Too Many Requests`. The Standard Tier cannot be raised; the Scaled Tier is billed and has no free daily allowance.
- Confirmed: « Standard Tier limits and Scaled Tier billing take effect across all projects on April 1, 2027 ».

## Creating the Google project and its client

Jarvis's maintainers do this once for the official builds ([ADR-0121](../decisions/ADR-0121-google-client-of-jarvis.md)), with an account of the project: its contact address is shown to every user who signs in. They publish the app as External instead of step 3, then keep the client's id and secret in the repository's secrets `JARVIS_GOOGLE_CLIENT_ID` and `JARVIS_GOOGLE_CLIENT_SECRET`. A developer who builds Jarvis from its sources follows the steps below for their own account, and sets the two variables before building. Agents never create the project nor its keys.

1. In the [Google Cloud console](https://console.cloud.google.com/), create a project (IAM & Admin, Create a Project).
2. Enable the Google Calendar API and the Calendar MCP API for Agenda, the Gmail API and the Gmail MCP API for Gmail, the Google Drive API and the Drive MCP API for Drive, the Google Sheets API and the Sheets MCP API for Sheets, the Google Docs API and the Docs MCP API for Docs, and the Google Slides API and the Slides MCP API for Slides (APIs & Services, Library). Personal mode enables them itself.
3. In Google Auth Platform, choose the Personal mode audience: only your account will sign in, with no verification by Google.
4. In Data Access, add the scopes: for Agenda `calendar.events`, `calendar.events.readonly`, `calendar.calendarlist.readonly` and `calendar.events.freebusy`; for Gmail `gmail.readonly`, `gmail.compose` and `gmail.modify`, plus `gmail.settings.basic` to create filters; for Drive `drive.readonly` and `drive.file`; for Sheets `spreadsheets`; for Docs `documents`; for Slides `presentations`.
5. In Clients, create a client of type « Desktop app » (Personal mode offers it for a client that signs in through a loopback redirect, as Jarvis does; to prototype with the sign-in), choose « Use this client for an AI-powered agent » ([configure-mcp-servers](https://developers.google.com/workspace/guides/configure-mcp-servers)), then give its client id and its secret to the build. Google treats a desktop app's secret as public: « desktop apps are public clients and cannot keep secrets confidential » ([native-app](https://developers.google.com/identity/protocols/oauth2/native-app)). Its terms still forbid it in public code.

To offer Gmail to other people from one project, the project's owner asks for verification in Google Auth Platform (Verification Center) after publishing the app as External. This needs a public home page and privacy policy on a domain they own, verified in Search Console, a demo video of the sign-in, a reason for each restricted scope, then the CASA assessment by an approved assessor, renewed every year.

The home page and the privacy policy Google asks of a published external application are `docs/site/`, which `.github/workflows/site.yml` publishes to GitHub Pages; the repository's Pages source is « GitHub Actions ». A change in what Jarvis reads, keeps or sends changes `docs/site/privacy.html` in the same pull request. For the verification, Google wants both pages on a domain whose ownership can be proven ([home page](https://support.google.com/cloud/answer/13807376), [privacy policy](https://support.google.com/cloud/answer/13806988)); it does not say whether a `github.io` address is enough.

## Outlook

Microsoft publishes no MCP server for a personal Outlook account:

- Work IQ MCP is tenant-only and billed by use, and needs an administrator's consent ([overview](https://learn.microsoft.com/en-us/microsoft-365-copilot/extensibility/work-iq/mcp/overview), [permissions](https://learn.microsoft.com/en-us/microsoft-365-copilot/extensibility/work-iq/permissions)).
- The Agent 365 Mail and Calendar servers are legacy, « don't use in production environments or new projects » ([tooling-servers-overview](https://learn.microsoft.com/microsoft-agent-365/tooling-servers-overview)).
- The MCP Server for Enterprise reads the directory only ([overview](https://learn.microsoft.com/graph/mcp-server/overview)).

| Community server | License | Activity | Transport | Verdict |
|---|---|---|---|---|
| [softeria/ms-365-mcp-server](https://github.com/softeria/ms-365-mcp-server) | MIT | v0.205.1, 2026-12-13; about 1,200 stars | stdio; Streamable HTTP with `--http`, with protected resource metadata and a PKCE proxy to Entra | **Chosen** |
| [littlebearapps/outlook-assistant](https://github.com/littlebearapps/outlook-assistant) | MIT | v3.14.2, 2026-11-16 | stdio | Rejected: tokens in a plaintext JSON file, an Azure app the user must register |
| [mpalermiti/outlook-mcp](https://github.com/mpalermiti/outlook-mcp) | MIT | v1.36.2, 2026-12-12 | stdio; HTTP with a fixed bearer token | Rejected: no MCP authorization, an Azure app the user must register, Python |
| ryaker/outlook-mcp, elyxlz/microsoft-mcp | none in the repository | last commit in 2026-03 and 2025-06 | stdio | Rejected: no license, unmaintained |

Softeria's server, read on 2026-12-14:

- Confirmed: mail and calendar of personal and work accounts through Microsoft Graph. `--preset mail,calendar` narrows the tools; `--read-only` (`src/cli.ts`) drops every tool that is not a GET. Its tools can send mail (`send-mail`, `reply-mail-message`, `forward-mail-message`) and delete mail and events, one of them for good (`delete-mail-message-skip-deleted-items`).
- Confirmed: no telemetry. The only hosts in `src/` are Microsoft's sign-in and Graph.
- Caution: Node 20 or later. Its default Azure app is Softeria's own (`src/cloud-config.ts`), so the consent page names them; Jarvis registers its own. A personal account needs `MS365_MCP_TENANT_ID=consumers`, because refresh tokens issued through `common` are refused at the first refresh. The token cache is encrypted with a key kept in the system credential store through `keytar`, but without `keytar` the key goes to a `.cache-key` file beside it. `--http` binds every interface unless given `127.0.0.1:<port>`.
- Consequence: Outlook enters the catalogue once Jarvis can start a local MCP server for a connection: Node, a pinned version of the server, Jarvis's own Azure app, `--http 127.0.0.1:<port>`.
