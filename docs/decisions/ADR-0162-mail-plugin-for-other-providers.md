# ADR-0162: `jarvis.mail` reads and sends for the providers that take a password

- Status: Proposed, amended by [ADR-0189](ADR-0189-outlook-over-microsoft-graph.md) (an Outlook mailbox never linked gives way too); points 4 and 7 superseded by [ADR-0233](ADR-0233-a-card-says-who-an-action-goes-to.md)
- Date: 2026-12-26
- Ticket: JAR-477; points 4 and 7 amended by JAR-722
- Supersedes, in [ADR-0085](ADR-0085-mail-plugin.md): sorting and its way back (points 4 and 5, `UID MOVE` in point 3), rules and writing templates kept by the plugin (points 6 and 8), and « Toujours » on a mail sent (point 8, restored by [ADR-0084](ADR-0084-tool-permission-set-by-the-user.md))

## Context

Gmail is reached through its connection, whose sending is asked each time ([ADR-0122](ADR-0122-mail-sent-after-a-card.md)). A mailbox at another provider (Free, Orange, OVH…) has no MCP server to connect to. `jarvis.mail` read and sent over IMAP and SMTP before it was removed for the connections; the mail templates are since a plugin of their own ([ADR-0098](ADR-0098-mail-templates-plugin.md)).

## Decision

1. **The plugin comes back reduced**: `mail.list`, `mail.thread` and `mail.send`. No tool changes the mailbox: the port only reads (`LIST`, `EXAMINE`, `SEARCH`, `FETCH` with `BODY.PEEK`). It keeps no file. Points 1, 2 and 9 of ADR-0085 hold (IMAP over implicit TLS, SASL, the account as the plugin's settings), with `imap-proto` and `lettre`.
2. **Without a typed IMAP server, a tool call asks Thunderbird's autoconfig database over HTTPS by the address's domain alone**: at most 2 MiB are read, no redirect is followed, and only ASCII host names are accepted. The servers shown are only those the plugin can use with a password: password login, IMAP over implicit TLS, and SMTP over TLS or STARTTLS. The user enters them in « Fonctions »; nothing found is used or saved, so a password never goes to a server the user did not enter. When the database answers nothing usable, or the database cannot be reached, no server is proposed and the message still asks the user to type them. The SMTP server is never taken from the database when the user typed the IMAP server.
3. **A mail sent is asked each time**, on a card that shows it whole: `send_mail` is `this_time_only`, for a plugin as for a connection, and « Toujours » no longer covers it.
4. **The guards of a connection that sends hold for any tool that declares it sends**: a manifest says `mail = "reads"`, `"drafts"` or `"sends"` on each tool that touches mails, and the core reads that, never a plugin id or a tool name; a connection's server declares nothing Jarvis trusts, so its tool's name alone tells. The guards are these: a recipient or a copy whose address nothing of the conversation gives is refused before the card, and the « Mail envoyé » receipt follows only a send that was done. The core does not read the answer for such a claim.
5. **A mail that may have left is not said unsent.** The login is tried on a connection of its own, so a failure there sends nothing; once the mail is given to the server, anything but its refusal says it may have been sent, and nothing is sent again.
6. **The SMTP encryption is a setting**, `smtp_security`: `auto` (the default: STARTTLS on port 587, TLS at once on any other), `tls` or `starttls`. An empty SMTP port is 587 with `starttls`, 465 otherwise. STARTTLS is required, never opportunistic, and no value sends in clear; an unknown value is refused.
7. **While a plugin that declares `mail` serves, a Gmail account never linked is not proposed**: « lis mes mails » reads the mailbox the user set up. An account linked before can still be reconnected. A call to link it anyway is refused, saying to turn that function off first.

## Consequences

- OAuth only providers, Outlook.com among them, stay out.
- A mail sent is not copied into the sent folder by the plugin; a provider that does it itself shows it there.
- No draft, attachment, sorting or deletion.
- Each send logs in twice.
- A server whose response nests parentheses without end can stop the plugin's process (`imap-proto` recurses); the host restarts it.
- « Fonctions » still offers « Toujours » on `mail.send`, as it does on a setting asked each time: it changes nothing.
- The plugin is off by default and shipped by the installers. It reaches no real mailbox in CI: the mail servers are tried at recette.
- The address's domain, sometimes a personal one, is sent to Mozilla's autoconfig service when a tool needs the IMAP server the settings lack.
- A user who had set only their address and password (Gmail, Free, Orange) must type the IMAP and SMTP servers after the update.
- The database gives a local-part identifier for some domains (Free, for example), where the plugin used to send the whole address; the `username` setting keeps its default of the whole address.

## Sources

- Thunderbird's autoconfig base: <https://autoconfig.thunderbird.net/v1.1/>, served from <https://github.com/thunderbird/autoconfig> (MPL-2.0).
- RFC 8314 (implicit TLS, ports 993 and 465), RFC 5321 section 4.5.4.2 (a mail given and not acknowledged may be delivered).
- `lettre` 0.11: the asynchronous transport's `timeout` bounds the connection only.
