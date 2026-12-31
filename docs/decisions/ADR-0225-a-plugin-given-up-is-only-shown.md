# ADR-0225: A plugin given up is only shown

- Status: Proposed
- Date: 2026-12-31
- Ticket: JAR-846
- Supersedes: the question of point 1 and points 4 and 5 of [ADR-0061](ADR-0061-plugins-restarted-by-voice.md), and the consequence of [ADR-0219](ADR-0219-only-stop-yes-and-no-act-without-the-model.md) on a plugin's notice

## Context

A plugin given up after its restarts was told in a fixed sentence, said aloud during a conversation, which asked whether to restart it, without the model. The developer decided on 30 December to remove it without a replacement or a measure.

## Decision

1. **The notice says that the plugin no longer answers and was turned off.** It asks nothing.
2. **It is shown, never said**, whether a conversation is on or not. It still closes when the plugin is turned on or off.
3. **A plugin given up again gets the same notice**: with no question, there is no loop to prevent.

`plugins.enable` does not change: it restarts a plugin given up, and turns on one the user left off only after the user's « oui » on a card ([ADR-0099](ADR-0099-plugins-off-offered-by-the-model.md)). A model that cannot answer keeps its fixed sentence, said aloud.

## Consequences

- A plugin's failure is no longer heard: the user sees it on screen.

## Sources

- JAR-846; audit of 29 December 2026, R12.
