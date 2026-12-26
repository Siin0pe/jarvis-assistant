# ADR-0085: What `jarvis.mail` may do to a mailbox, and how it reaches it

- Status: Superseded in part: points 1, 2 and 9 hold again, the rest is replaced, by [ADR-0162](ADR-0162-mail-plugin-for-other-providers.md); Gmail is reached through its connection
- Date: 2026-12-13
- Tickets: JAR-29, JAR-30, JAR-373

## Context

The mail plugin reads a mailbox, summarizes a conversation (EF-19) and sorts mails by rules the user writes as sentences, never deleting a mail, with a way back (spec §6.4.2). The model chooses each mail and folder, after reading mails whose text a stranger wrote ([ADR-0030](ADR-0030-untrusted-sources-on-the-card.md)). The account's password must reach the plugin without being written to disk or logged ([ADR-0014](ADR-0014-windows-linux-macos.md)).

Every IMAP client crate on crates.io (`async-imap`, `imap`, `imap-types` with `imap-next`) depends on `chrono`, which the workspace keeps out (RUSTSEC-2026-0543, `cargo deny`).

## Decision

1. **IMAP over implicit TLS**, port 993 by default (RFC 8314). `imap-proto` parses the server's responses; the plugin writes its few commands itself. TLS goes through `tokio-native-tls`: the system's TLS and trust store, as `jarvis.websearch` uses `native-tls`.
2. **Login with SASL `PLAIN`** when the server offers it, else `LOGIN` with quoted strings; a server that offers neither over TLS is refused. OAuth (`XOAUTH2`) is not built: Gmail and iCloud need an application password, and Outlook.com accounts cannot log in with a password.
3. **The port has no way to delete.** The plugin sends `CAPABILITY`, `AUTHENTICATE`/`LOGIN`, `LIST`, `EXAMINE`/`SELECT`, `UID SEARCH`, `FETCH` with `BODY.PEEK` (nothing is marked read) and `UID MOVE` (RFC 6851). It never sends `STORE`, `EXPUNGE`, `COPY` or `DELETE`. A server without `MOVE` is refused: a move there is a copy and a deletion.
4. **A sort never stands for a deletion**: a folder marked `\Trash` or `\Junk` (RFC 6154), or named like one, is refused as a destination.
5. **A sort is checked whole before anything moves**: every folder exists, every mail exists and has a `Message-ID`. The `Message-ID` finds the mail again after the move, since its UID changes; `mail.undo` moves the mails of a sort back, and reports those moved elsewhere meanwhile.
6. **The rules are the user's sentences**, kept as written in the plugin's own file with the latest sorts (`mail.json`); the model reads them and decides each move. No rule runs by itself.
7. **Permissions**: the readers are read-only, `mail.list` and `mail.thread` return untrusted output; `mail.sort` and `mail.undo` ask on a card by default (`move_mail`). Off by default.
8. **Writing and sending (EF-20).** Templates are the user's subject and text with fields in braces, `{prénom}`, kept in `mail.json`; `mail.draft` fills one, or takes a text, and sends nothing. `mail.send` sends over SMTP with `lettre`: implicit TLS on port 465 by default (RFC 8314), STARTTLS required on 587, the system's TLS, the same user name and password as IMAP. Each mail is asked on a card that shows its recipients, copies, subject and text: `send_mail` asks by default, and the user may set `mail.send` to « Toujours » or « Jamais » in « Fonctions », or answer « Toujours » on the card (ADR-0084). Each recipient piece holds one address, a subject one line, so the mail goes only where the card says. An answer carries `In-Reply-To` and `References`, so it stays in its thread.
9. **The account is the plugin's settings** (`host`, `port`, `username`, `password` as a secret, and for sending `smtp_host`, `smtp_port` and `address` when the user name is not an address), read from `JARVIS_SETTING_<KEY>`; without them the mailbox tools say what to set and the rules and templates stay usable.

## Consequences

- Any IMAP provider with a password or an application password works; one with OAuth only does not.
- A thread is the mails of the same folder and of the sent folder that reference its first mail; a reply whose client dropped `References` is missed.
- Outlook through COM is not built: it would be a second backend of the same port, in a module per system.
- A mail sent is not copied into the sent folder: a provider that copies it itself (Gmail) shows it there, another does not.
- A draft is the tool's answer, not a mail saved in the drafts folder.
- A sort's undo is a tool the model calls on « annule »; the HUD's « Annuler » button is not offered, as a plugin result carries no `undo` yet.

## Sources

- RFC 3501 (IMAP4rev1): sections 2.2, 4.3, 5.1.3, 6.2.2, 7.
- RFC 5321 (SMTP), RFC 6409 (submission, port 587), RFC 5322 section 3.6.4 (`In-Reply-To`, `References`).
- RFC 6851 (IMAP `MOVE`), RFC 6154 (special-use folders), RFC 8314 (implicit TLS, port 993), RFC 4616 (SASL `PLAIN`).
- [RUSTSEC-2026-0543](https://rustsec.org/advisories/RUSTSEC-2026-0543): `chrono` unmaintained.
- `imap-proto` 0.17 and `async-imap` 0.12 manifests on crates.io (the latter's `chrono` dependency).
