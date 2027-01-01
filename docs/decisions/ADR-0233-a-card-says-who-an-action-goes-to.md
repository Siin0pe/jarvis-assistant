# ADR-0233: A card says who an action goes to; no tool declares what it does for mails

- Status: Proposed
- Date: 2027-01-01
- Ticket: JAR-865
- Supersedes: points 4 and 7 of [ADR-0162](ADR-0162-mail-plugin-for-other-providers.md)

## Context

A manifest said `mail = "reads"`, `"drafts"` or `"sends"` on each tool that touched mails, a connection's tool was taken to send by its name (`send`, `reply`, `forward`), and the agent loop left a mailbox never linked out of its proposals while a mail plugin served. The core therefore knew what a mail is. The last rule no longer applied to anything: no known service is shipped, so no account of the catalogue is a mailbox.

## Decision

1. **A `people` field of a card may be `required`**: the action goes to the people it names. A call naming nobody in any `people` field is then refused, and its title and receipt name who gets it. A draft marks none, so it is never said as sent. A calendar event, whose guests may be none, marks none either.
2. **The declared effect guards the rest**: a plugin's tool with no `people` field that changes something off the computer has the addresses of its `to` and `cc` arguments checked; one with no card at all that also asks each time is shown whole.
3. **`mail` leaves the manifest, and nothing is read from a tool's name.** A manifest that still writes it is refused.
4. **No account is held back for a plugin.** The model is offered every account not connected.
5. **Each sending tool's label names its service** (« Envoyer un mail avec Gmail »), so the card says which mailbox sends.

## Consequences

- `PROTOCOL_VERSION` is 106.
- The installed Mail, Google and Outlook plugins must be updated with Jarvis: their new versions drop `mail`.
- A plugin that sends and forgets `required` loses the title naming the recipients and the refusal of a call naming nobody; its addresses are still checked.
