# ADR-0162: `jarvis.mail` reads and sends for the providers that take a password

- Status: Proposed
- Date: 2026-12-26
- Ticket: JAR-477
- Supersedes, in [ADR-0085](ADR-0085-mail-plugin.md): sorting and its way back (points 4 and 5, `UID MOVE` in point 3), rules and writing templates kept by the plugin (points 6 and 8), and « Toujours » on a mail sent (point 8, restored by [ADR-0084](ADR-0084-tool-permission-set-by-the-user.md))

## Context

Gmail is reached through its connection, whose sending is asked each time ([ADR-0122](ADR-0122-mail-sent-after-a-card.md)). A mailbox at another provider (Free, Orange, OVH…) has no MCP server to connect to. `jarvis.mail` read and sent over IMAP and SMTP before it was removed for the connections; the mail templates are since a plugin of their own ([ADR-0098](ADR-0098-mail-templates-plugin.md)).

## Decision

1. **The plugin comes back reduced**: `mail.list`, `mail.thread` and `mail.send`. No tool changes the mailbox: the port only reads (`LIST`, `EXAMINE`, `SEARCH`, `FETCH` with `BODY.PEEK`). It keeps no file. Points 1, 2 and 9 of ADR-0085 hold (IMAP over implicit TLS, SASL, the account as the plugin's settings), with `imap-proto` and `lettre`.
2. **An address and a password are enough for a closed table of providers** (Gmail, Free, Orange and Wanadoo), each with the servers its own documentation gives, ports 993 and 465, the SMTP server only with its IMAP one. For any other domain the user types the servers: none is guessed from the domain, so a password never goes to a server nobody named.
3. **A mail sent is asked each time**, on a card that shows it whole: `send_mail` is `this_time_only`, for a plugin as for a connection, and « Toujours » no longer covers it.
4. **The guards of a connection that sends hold for the plugin**: a recipient or a copy whose address nothing of the conversation gives is refused before the card, and « mail envoyé » is backed only by a send that was done, or by a reading that may report one.
5. **A mail that may have left is not said unsent.** The login is tried on a connection of its own, so a failure there sends nothing; once the mail is given to the server, anything but its refusal says it may have been sent, and nothing is sent again.
6. **The SMTP encryption is a setting**, `smtp_security`: `auto` (the default: STARTTLS on port 587, TLS at once on any other), `tls` or `starttls`. An empty SMTP port is 587 with `starttls`, 465 otherwise. STARTTLS is required, never opportunistic, and no value sends in clear; an unknown value is refused.
7. **While the plugin serves, a Gmail account never linked is not proposed**: « lis mes mails » reads the mailbox the user set up. An account linked before can still be reconnected. A call to link it anyway is refused, saying to turn the plugin off first.

## Consequences

- OAuth only providers, Outlook.com among them, stay out.
- A mail sent is not copied into the sent folder by the plugin; a provider that does it itself shows it there.
- No draft, attachment, sorting or deletion.
- Each send logs in twice.
- A server whose response nests parentheses without end can stop the plugin's process (`imap-proto` recurses); the host restarts it.
- « Fonctions » still offers « Toujours » on `mail.send`, as it does on a setting asked each time: it changes nothing.
- The plugin is off by default and shipped by the installers. It reaches no real mailbox in CI: the providers are tried at recette.

## Sources

- Gmail: <https://developers.google.com/workspace/gmail/imap/imap-smtp>, <https://support.google.com/accounts/answer/185833>.
- Free: <https://assistance.free.fr/articles/609>.
- Orange: <https://assistance.orange.fr/ordinateurs-peripheriques/installer-et-utiliser/l-utilisation-du-mail-et-services-associes/mail-orange/parametrer-la-boite-mail/mail-orange-comment-acceder-a-sa-boite-mail-orange-depuis-une-application-ou-un-logiciel-de-messagerie-non-fourni-par-orange_434630-964290>.
- RFC 8314 (implicit TLS, ports 993 and 465), RFC 5321 section 4.5.4.2 (a mail given and not acknowledged may be delivered).
- `lettre` 0.11: the asynchronous transport's `timeout` bounds the connection only.
