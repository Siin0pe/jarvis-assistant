# ADR-0083: Jarvis goes back to rest without a word, and pauses only when asked

- Status: Accepted; point 4 (no listening tool for the model) replaced by [ADR-0101](ADR-0101-model-pauses-and-stops-itself.md); the spoken pause phrases of point 3 amended by [ADR-0195](ADR-0195-four-slots-and-a-short-intent-request.md); « merci » in point 1 superseded by [ADR-0219](ADR-0219-only-stop-yes-and-no-act-without-the-model.md)
- Date: 2026-12-13
- Ticket: JAR-350
- Replaces: [ADR-0081](ADR-0081-listening-paused-by-the-model.md)

## Context

Three mechanisms paused listening: the automatic pause after `autoPauseMs` without an exchange (EF-28), the end of the follow-up windows after 3 requests without « Jarvis » (JAR-240), and the model's `listen.pause` (ADR-0081). Each one led to `Paused`, and the same conversation went on at the next wake, however long after. The user could not tell rest from a pause.

## Decision

1. **Rest by default.** Jarvis waits for his name or the shortcut (`Idle`). When a listening window ends (8 s after a wake, 20 s after an answer), after `autoPauseMs` without an exchange, after « merci », or when the answer to the third request without « Jarvis » ends, he goes back to `Idle` and says nothing. The conversation is kept: the next wake goes on with it.
2. **The conversation's end.** After 5 minutes without an exchange (`ListenTimeouts::session_end`, `SESSION_END`), the conversation closes as `listen.stop` closes it: listening stops, the session goes to the history and gives its requests to the memory, and the next wake opens a new one. A turn or Jarvis's speech holds it off, as they hold the return to rest. The 5 minutes were decided on 2026-12-13; they are not a setting of the screen.
3. **A pause only when asked.** `Paused` comes only from the direct command (« pause », « arrête de m'écouter », « stop listening to me », and the phrases of ADR-0081's point 5) and from the HUD's `listen.pause` (the orb's menu, the tray, the shortcut). A pause keeps the conversation for as long as it lasts, the conversation's end included. The HUD shows « En pause », apart from « Au repos ».
4. **No listening tool for the model.** `listen.pause` is no longer a core tool: a direct command is recognized word for word, and the model never stops listening by itself.

## Consequences

- One tool less in every request (about 60 tokens of the 2,000 of §6.2).
- A request to stop worded freely (« laisse-moi tranquille un moment ») goes to the model, which answers it; the window still ends 20 s later and Jarvis goes back to rest.
- The orchestrator's voice task also waits for the conversation's end (`ListenController::session_ended`), and closes the session only if no wake, exchange or turn came since (`take_session_due`).
