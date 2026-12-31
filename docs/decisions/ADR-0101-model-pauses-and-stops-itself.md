# ADR-0101: The model pauses or stops itself when the user asks it in their own words

- Status: Proposed; the spoken pause phrases of its JAR-485 amendment amended by [ADR-0195](ADR-0195-four-slots-and-a-short-intent-request.md); point 5 superseded by [ADR-0216](ADR-0216-phrases-about-the-answer-go-to-the-model.md); the pause phrase of point 2 superseded by [ADR-0231](ADR-0231-no-fixed-phrase-while-jarvis-works.md)
- Date: 2026-12-13
- Ticket: JAR-375
- Replaces: point 4 of [ADR-0083](ADR-0083-rest-and-pause-on-request.md)

## Context

A direct command is recognized only when it is said alone. « Pause, s'il te plaît » or « mets-toi en pause » goes to the model, which reads « pause » as a reminder or a timer to pause, and « arrête de parler » worded freely gets an answer instead of silence. « Jarvis, es-tu là ? » wakes Jarvis, and the model answers it at length.

Amended (JAR-485): « mets-toi en pause », « tais-toi un moment » and « laisse-moi tranquille » are now direct commands, and a pause typed alone pauses as one said.

## Decision

1. **Two core tools, always offered, with no argument.** `listen.pause` does what the direct command « pause » does (EF-26): the turn's relay calls `ListenController::pause`, the direct command's path, when it sees the call; the conversation is kept, and « Jarvis » takes it up again. `turn.stop` does what « stop » does (EF-05): the relay cuts the voice, and the turn ends interrupted. Each description says when to call it.
2. **Each ends the turn.** The loop does not ask the model again after either. A pause ends with the direct command's phrase (« Je me mets en pause. », `quiet_tool::paused_text`), unless the model already said something in the turn; a stop says nothing more.
3. **No card and no announcement** (`read_only`), even after text from outside (ADR-0030): both only take a capability away, as the direct commands do. They check their arguments: an empty object only.
4. **The tools' descriptions** say that « pause » alone is for Jarvis and that a request to stop talking, in any words, calls `turn.stop`. They stay short and their schema leaves `additionalProperties` out (`check` refuses any argument): the tools are always offered and share the system prompt's 2,000 tokens (§6.2), which the system prompt's other lines already nearly fill. The system prompt adds no line of its own: « tu es là ? » is answered by the direct command of point 5. The tools bench measures these texts against the real model before the decision is accepted (`crates/jarvis-core/AGENTS.md`, « The model and its prompt »).
5. **« es-tu là », « tu es là », « are you there » said alone are a direct command** (`DirectCommand::Presence`): the core answers « Oui, je suis là. » (« Yes, I'm here. ») without the model, and the answer opens a follow-up window like any other. The same words followed by anything else go to the model.
6. **No `listen.stop` for the model**, as in ADR-0081's point 2: closing the conversation on a sentence that may be misheard loses its context for good.

What stays of ADR-0083: rest by default, the conversation's end after 5 minutes, and a pause that keeps the conversation for as long as it lasts. `Paused` comes from the direct command, the HUD's `listen.pause`, and the model's `listen.pause` when the user asks for it.

## Consequences

- Two more core tools in every request, about 120 tokens of the 2,000 of §6.2 (the prompt's budget test counts them).
- A model that calls `listen.pause` without being asked pauses listening; « Jarvis » undoes it, and the call shows in the HUD like any other step. A `turn.stop` called by mistake cuts one answer, as a « stop » misheard does.
- Rest and pause stay apart on screen: « Au repos » and « En pause ».
