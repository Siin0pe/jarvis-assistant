# ADR-0122: Jarvis sends a mail after one card that shows all of it, and answers Google's approval with that « oui »

- Status: Proposed
- Date: 2026-12-22
- Ticket: JAR-488
- Replaces, in [ADR-0104](ADR-0104-connection-catalogue.md): « A Google entry uses `/mcp/v1self` »

## Context

With `/mcp/v1self`, Jarvis writes drafts and never sends one: « envoie-le » fails. Google's whole endpoint, `/mcp/v1`, sends, but asks the client an approval before a mail leaves ([guide](https://developers.google.com/workspace/guides/mcp-elicitation)). The exchange belongs to protocol 2026-07-28: the server answers a call with `input_required`, a form and a sealed state; the client calls again with the same arguments, the user's choice and that state. Without the declared capability, the call is refused.

A mail sent cannot be taken back, and a mail read may hold a text that pushes the model to write to someone (ADR-0030).

## Decision

- **One confirmation, Jarvis's card.** The gate asks before the call, and the « oui » answers Google's form with `ALLOW_ONCE`, for this call only (`jarvis-plugins`' `approval`). Google's lasting choices are never taken. When no card asked the call, or the form asks anything else, Jarvis answers nothing, nothing runs, and the model is told why.
- **A connection's tool that cannot be taken back is asked each time** (`PermissionReason::OnlineIrreversible`, or `SendMail` for Gmail's two sending tools and Outlook's one): « Toujours » and the rules do not cover it. It is known by its server and its name, never by what the server claims (`connections/policy.rs`).
  - Any server: a name holding `send`, `reply`, `forward`, `delete`, `share`, `trash`, `clear`, `formula`, `replace`, `remove`, `destroy`, `purge`, `drop`, `erase`, `publish`, `post`, `invite`, `cancel`, `pay`, `transfer`, `merge`, `move` or `create_filter`.
  - A server outside the catalogue: every other tool too, unless the first word of its name is `get`, `list`, `search`, `read`, `find`, `fetch`, `view`, `count`, `check`, `describe`, `suggest`, `draft`, `label` or `unlabel`, and the name holds no `create`, `add`, `update`, `set`, `write`, `insert`, `upload` or `edit`. A list of irreversible words alone lets a verb it forgot run under « Toujours ». The cost: a prefixed name (`notion-search`) or a creation is asked each time.
- **The card shows everything the call holds**, from its arguments (`permissions::sending_card`): every recipient, hidden copies included, the subject, the whole text. This holds for every call of a connection, whatever its reason to ask: a draft, an event or a filter shows its arguments too. Jarvis words the card's title and its sentence only for a tool that sends a mail or cannot be taken back, and a dedicated card (Drive, Sheets, Docs, Slides) has the last word. A mail is named only for a call whose reason is `send_mail`: a plugin's tool that declares it, Gmail's `send_message` and `forward`, and Outlook's `outlook_send_message`, known by their server and their exact name (`connections/policy.rs`). Any other tool that cannot be taken back is « Utiliser « … » en ligne », whatever its name or its `to`: a date, a folder, or the recipient of a server Jarvis does not know, which the card's text still shows. After a text from outside, « oui » is a click and not a word, as for any step that leaves the computer (ADR-0106).
- **Google's servers offer a closed list of tools** (`Offered`): a tool Google adds later is not offered until Jarvis names it. Agenda and Gmail keep Google's words (`Kept::Only`, their names in `jarvis-protocol`), Drive, Sheets, Docs and Slides Jarvis's (`Kept::Reworded`).
- **A tool whose arguments do not say what it does is not offered**. Gmail's `reply` names no recipient, and Agenda's `delete_event` names an event by its id. `send_message` answers a mail too, its recipient written. `send_message` and `forward` lose `draftId`, `htmlBody` and `attachments`, which the card cannot show; a call that uses one all the same runs nothing.
- **Only a server registered by hand opens with 2026-07-28 and is told Jarvis answers forms.** Any other server opens as before and can ask nothing.
- **A recorded connection moves to the new address** when Jarvis starts, its sign-in kept: the rights asked are the same.

## Consequences

- `PROTOCOL_VERSION` is 52: `PermissionReason` has `online_irreversible`, `ConnectionChange` has `send_mail`.
- A draft sent by voice is sent as a new mail with the same recipients, subject and text; the draft stays in the drafts.
- A tool set to « Toujours » that Google wants approved (an event with guests) does nothing until it is set back to « Demander »; the model says so.
- A mail sent by a server outside the catalogue is announced « Utiliser « … » en ligne »: its recipient is on the card, not said aloud, and « oui, envoie-le » does not answer it.

## Not decided here

- Deleting an event: the card must first name the event.
- Attachments.
