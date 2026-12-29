# ADR-0192: A slow turn is only shown, with no wait sentence of the core

- Status: Proposed
- Date: 2026-12-29
- Ticket: JAR-786
- Amends: the spoken announcement of [ADR-0031](ADR-0031-wait-announcement.md) (decision 3), decision 3 of [ADR-0118](ADR-0118-turn-speech-pacing-and-stale-announcements.md) and decision 3 of [ADR-0108](ADR-0108-slow-tool-says-its-wait.md)

## Context

With no answer 6 s after a turn's start, the core said and showed « Je m'en occupe. » / « I'm on it. ». The developer asked on 2026-12-29 for that sentence to go. The HUD already shows the turn thinking on `turn.working`.

## Decision

1. **The core says and shows no sentence of its own when an answer is late**, in any language, and puts none in its place. The 6 s deadline and its text are removed.
2. **`turn.working` is unchanged**: at 1.5 s without answer text, or at once on a tool call or a plan.
3. **A slow tool's sentence is unchanged** (ADR-0108): declared by its plugin, said as the call starts, once per turn, never over an answer or a card, nothing after `speech.stop`, dropped if stale before playback. No elapsed time turns it off any more: a slow tool called late in a silent turn says its sentence.

## Consequences

- A long turn with no slow tool is silent until its answer. With the full screen hidden or the voice alone, nothing tells a slow answer from a lost request, the need JAR-80 stated.
- A relay follows the bus for the whole turn, as before, to see the plans that silence a slow tool's sentence.
- No protocol change and no stored data migrates.

## Sources

- JAR-786 (Linear).
- [ADR-0031](ADR-0031-wait-announcement.md), [ADR-0108](ADR-0108-slow-tool-says-its-wait.md), [ADR-0118](ADR-0118-turn-speech-pacing-and-stale-announcements.md).
