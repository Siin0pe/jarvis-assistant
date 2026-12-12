# ADR-0059: The model never takes the stop shortcut's keys, and the settings card reads in words

- Status: Accepted; the announcement of point 2 says only the new value since [ADR-0079](ADR-0079-announcement-written-to-be-heard.md)
- Date: 2026-12-08
- Ticket: JAR-214
- Completes [ADR-0055](ADR-0055-listening-settings-asked.md): the wake and pause shortcuts stay « direct »
- Decided by the orchestrator on the user's delegation, 2026-12-08

## Context

The stop shortcut's keys can be refused at start, when another application holds them, and freed
later. They were then « held by nobody », so the model could give them to the wake or pause shortcut,
which ask no card. At the next start the earlier shortcut took them and the stop was lost.

The card of a change showed the internal key and the raw value (« Changer le réglage followUpMs :
200000 ? »), with no value in use, no unit, and in French whatever the turn's language.

## Decision

1. `settings.set` never gives another shortcut the keys the stop shortcut is **set to**, nor the stop
   shortcut the keys another is set to, registered or not. It is refused with `shortcut_in_use` when
   the change applies: fail closed, whatever was answered on a card (the `actions` and `all` modes,
   and the stop shortcut in every mode, ask one first). The user may still do it on the settings
   screen (`shortcut.set`), where they see each shortcut's state.
2. The card, the announcement and the notice name each setting in words, give the new value and the
   one before, and write delays in seconds, in French or English. The card is worded in the turn's
   language.
3. The announcement is one sentence in one language: English only when every step of the plan is a
   `settings.set`, French otherwise (the other tools' `summary` templates are French). The turn's
   voice reads it, so on an English turn a French announcement is still read by the English voice,
   as every announcement was before.

## Consequences

- To give the stop shortcut's keys to another shortcut, the model must first change the stop
  shortcut, which asks a card.
- A rule « always » answered for such a refused change stays, and allows nothing the shell refuses.
- The HUD's own words around the card (buttons, hints) stay French, as the whole HUD.
