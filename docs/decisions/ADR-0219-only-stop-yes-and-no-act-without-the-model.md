# ADR-0219: Only « stop », « oui » and « non » act without the model

- Status: Proposed; the consequence on a plugin's notice superseded by [ADR-0225](ADR-0225-a-plugin-given-up-is-only-shown.md)
- Date: 2026-12-31
- Ticket: JAR-749
- Supersedes: the direct command of point 1 of [ADR-0061](ADR-0061-plugins-restarted-by-voice.md), « merci » in point 1 of [ADR-0083](ADR-0083-rest-and-pause-on-request.md) and in point 6 of [ADR-0155](ADR-0155-answer-awaited-by-a-plugin.md), the typed « oui » and « non » of [ADR-0156](ADR-0156-spoken-yes-needs-the-whole-announcement.md) and [ADR-0157](ADR-0157-card-answered-by-voice.md), and « merci » over a card in ADR-0157 and [ADR-0213](ADR-0213-card-answered-by-exact-yes-or-no.md)

## Context

Lists of exact phrases let the core act on the conversation before the model: closing the listening window or the session, opening a new conversation, turning the spoken answers off or on, restarting a plugin, and answering a card with a typed word. The developer decided on 30 December to remove them without a replacement or a measure.

## Decision

1. **A final transcript acts without the model only when it is « stop », « oui » or « non »** (« yes », « no »), with the folding of [ADR-0213](ADR-0213-card-answered-by-exact-yes-or-no.md). `DirectCommand` keeps `Interrupt`, `Yes` and `No`.
2. **Every other phrase is a request**: « merci », « au revoir », « nouvelle conversation », « coupe ta voix », « reparle », « relance-le » and their other forms.
3. **A typed text is always a request.** It answers no card: a card is answered by its buttons or aloud.
4. **The ready-made phrases of the removed commands go with them**, and `listen.close_window`, which only « merci » called. The phrases for a model that cannot answer, an update being installed and a « oui » the card did not take stay.
5. **No tool is added.** The model has `settings.set` (`voiceOutput`) and `plugins.enable`; it has none that ends or restarts a conversation, so text from outside can end none.

## Consequences

- « au revoir » or « coupe ta voix » no longer do anything without the model.
- No phrase closes the conversation or the listening window, or opens a new conversation: the HUD's and the tray's commands, the shortcuts and the timers do (EF-27, EF-28).
- A « merci » said over a card closes it with nothing run, and one typed or said over a running turn can end it, as any request does ([ADR-0190](ADR-0190-a-request-over-a-card-reads-it.md)).
- A typed « oui » no longer accepts a card, and `jarvis-cli`, which only submits text, answers none.
- A plugin's notice still asks whether to restart it, and the answer goes to the model (JAR-846).

## Sources

- JAR-749; audit of 29 December 2026, L3a, L3b, L3c.
