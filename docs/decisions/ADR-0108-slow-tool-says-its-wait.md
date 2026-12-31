# ADR-0108: A slow tool's wait is said by the core as the tool starts

- Status: Accepted; the sentence of `screen.look` superseded by [ADR-0231](ADR-0231-no-fixed-phrase-while-jarvis-works.md)
- Amended by: [ADR-0116](ADR-0116-tool-access-and-parsed-rules.md): the flags are one `access` (`reads`, `readsShallow`, `changesNothing`, `changes`), and the gate judges the tool parsed (`ToolRules`); [ADR-0118](ADR-0118-turn-speech-pacing-and-stale-announcements.md): spoken through `VoiceLink::speak_while` and dropped if the slow call ends before playback starts; [ADR-0192](ADR-0192-no-spoken-wait-sentence.md): no announcement of the core is left for it to replace; [ADR-0226](ADR-0226-general-rules-only-in-the-prompt.md): the prompt rule on announcing is gone
- Date: 2026-12-14
- Ticket: JAR-441

## Context

Some tools take far longer than a turn's usual wait: one look at the screen sends a capture to the vision projector, which reads it on the processor ([ADR-0088](ADR-0088-language-model-whole-on-the-gpu.md)) in tens of seconds. The spoken wait announcement ([ADR-0031](ADR-0031-wait-announcement.md)) comes 6 s after the turn's start and says only « Ça prend un peu plus de temps. »: the user does not know what Jarvis is doing, and the tool is `readOnly`, so no plan (« Je vais … ») says it either.

The model cannot say it: the system prompt tells it « Never announce what you are about to do », a line measured on the tools bench, since an intention written as text makes Qwen3.5-9B stop without calling its tool (`crates/jarvis-core/AGENTS.md`, « The model and its prompt »).

## Decision

1. **The manifest declares it, as the sentence itself**: a tool's `slow = { en = "…", fr = "…" }` is the sentence Jarvis says as the tool starts, in each language ([ADR-0082](ADR-0082-summaries-and-plugin-notices-in-each-language.md)). The field carries the sentence rather than a flag such as `slow = true`: only the plugin knows what its tool does, a sentence built by the core from the summary (« Regarder l'écran ») would not read as speech, and one field leaves no flag without its sentence. The validation refuses a blank sentence (`EmptyLabel`) and `slow` on a tool that is not `readOnly` (`SlowAnnounced`): such a tool has its plan announced already. `screen.look` declares « Je regarde ton écran. » / « I'm looking at your screen. ».
2. **The core says it, never the model**: the agent loop asks the gate (`PlanGate::slow`, read from the enabled plugins' policies) as an allowed call starts, and streams `EngineEvent::ToolSlow` with the sentence in the turn's language, between `ToolUse` and the call's run. The model's prompt and messages are unchanged, so the rule « Never announce what you are about to do » stands: the sentence is not in the answer, the history or the next request.
3. **It takes the spoken wait announcement's place, once per turn and never over an answer**: the turn's relay says it through the same spoken notice (`WaitAnnouncer::speak_now`, `Relay::announce`), at once, under the same rules: once per turn, never over an answer under way or after a plan, nothing after `speech.stop` or a cancel, only shown when the answers are not spoken (EF-14), closed at the first answer text. The 6 s announcement does not follow it. A second slow call of the turn, and a slow call after the model wrote text in the turn, say nothing: the user hears one wait per turn, and an answer under way is never cut.

## Consequences

- A turn that looks at the screen twice is announced once; the orb's « je m'en occupe » (`turn.working`) still shows the second look.
- A plugin's sentence is heard as Jarvis's own; it is written by the plugin's authors, as its summaries and labels are, and shown in the HUD as a notice.

## Sources

- [ADR-0031](ADR-0031-wait-announcement.md) (the wait announcement), [ADR-0082](ADR-0082-summaries-and-plugin-notices-in-each-language.md) (texts in each language), [ADR-0088](ADR-0088-language-model-whole-on-the-gpu.md) (the vision projector on the processor).
- Project specification, EF-14 (spoken answers).
