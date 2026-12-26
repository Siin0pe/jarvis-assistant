# ADR-0098: Mail templates are a plugin that sends nothing; the model sends the filled mail through a mail connection

- Status: Proposed; the filled mail may also leave through `jarvis.mail` ([ADR-0162](ADR-0162-mail-plugin-for-other-providers.md))
- Date: 2026-12-13
- Ticket: JAR-400

## Context

The user keeps mails they write again and again, with a few words that change (`{prénom}`, `{numéro}`). Mail itself goes through MCP connections to the services people use, Gmail and Outlook ([ADR-0085](ADR-0085-mail-plugin.md) superseded): the connection's tools reach the mailbox, and a send is reviewed by the permission gate like any other step.

A template filled and a mail sent are two steps of different weight: filling changes nothing, sending cannot be taken back. A small model chains them less well than a 27 or 35 billion parameter one, so each step's text says what comes next.

## Decision

1. **`jarvis.mail_templates` keeps and fills templates, and sends nothing.** A template is a name, a subject on one line and a text, with fields in braces; `mail_templates.list`, `mail_templates.add`, `mail_templates.update`, `mail_templates.remove` and `mail_templates.fill` are its tools. It has no right outside its own file, `mail-templates.json` in its data folder, and is off by default.
2. **A template is called by its name**, unique whatever the case: the user says « la relance devis », the model passes it as written, and no summary or card shows an identifier ([ADR-0082](ADR-0082-summaries-and-plugin-notices-in-each-language.md)).
3. **A fill names the fields still without a value**, as a result that tells the model to ask the user for them and fill again; a value for a field the template does not have is refused with its fields. A blank value counts as none.
4. **The model sends the filled mail with the send tool of the user's mail connection.** The fill's result and the tools' descriptions say so: the fill first, then the send with exactly the filled subject and text. The send is a call of the connection, so the gate reviews it on its own card, after the fill's result is known; this plugin never reaches the network.
5. **The readers are read-only** (`list`, `fill`); adding and removing a template follow each tool's permission ([ADR-0084](ADR-0084-tool-permission-set-by-the-user.md)) and ask for no confirmation reason. The templates are the user's words: no output is untrusted.
6. **The system prompt names neither the plugin nor the chain**: a prompt line is kept only once measured against the real model ([crates/jarvis-core/AGENTS.md](../../crates/jarvis-core/AGENTS.md)), so the guidance lives in the tools' descriptions and in the fill's result, which the model reads only when the plugin is on.

## Consequences

- Writing from a template works with any mail connection whose tools send a mail, and with none of them the fill still gives the text to copy.
- A template carries no recipient: the user names it in the request, or the model asks.
- Sending through a connection depends on its tools' names and arguments, which its server chooses; the fill's result names the send tool by role, not by name.

## Sources

- [Model Context Protocol, Tools](https://modelcontextprotocol.io/specification/2025-11-25/server/tools): a tool's description is what the model reads to choose it.
