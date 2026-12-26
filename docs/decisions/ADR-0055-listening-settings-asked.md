# ADR-0055: Listening settings changed by the model are asked, and its delays capped

- Status: Accepted; point 2 (the model's delay ceiling) superseded by [ADR-0159](ADR-0159-no-ceiling-on-listening-delays.md)
- Date: 2026-12-08
- Ticket: JAR-200
- Supersedes, for these five settings: [ADR-0052](ADR-0052-settings-changed-by-the-model.md)
  point 3 (their « direct » category) and its two consequences about listening delays and shortcuts

## Context

ADR-0052 made the listening delays, echo cancellation and the shortcuts « direct ». A text from
outside could lead the model to set a delay to 4,294,967,295 ms (about 49 days) with only a notice:
the microphone would keep listening. It could as well turn echo cancellation off, or move the
shortcut that stops Jarvis.

## Decision

1. `idleTimeoutMs`, `followUpMs`, `autoPauseMs`, `echoCancellation` and `shortcutStop` need the
   user's « oui » on a card each time the model changes them: in every validation mode, whatever a
   rule allows, never « always ».
2. A delay the model asks for is at most ten times its default: 80 s, 200 s and 600 s. Above, or 0,
   it is refused before any card. `settings.get` gives the ceiling.
3. The ceiling and the card are for the model only: the settings screen is unchanged.

## The ceiling's values

Each ceiling is ten times the delay's default, the fallback decided for these delays.

## Consequences

- To go past a ceiling, the user sets the delay on the settings screen.
- A delay the user set above the ceiling cannot be put back by the model.
- Wake word, the microphone and the wake and pause shortcuts stay « direct »
  (ADR-0052).
