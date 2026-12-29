# ADR-0097: A follow-up window hears every reply but a flow of speech

- Status: Proposed; point 4 superseded by [ADR-0193](ADR-0193-remove-follow-up-cues-and-relink-verbs.md)
- Date: 2026-12-14
- Tickets: JAR-388, JAR-438

## Context

After each answer, Jarvis listens 20 s without « Jarvis » (`followUpMs`, [ADR-0083](ADR-0083-rest-and-pause-on-request.md)). Whatever transcript comes in that window is a request, up to 3 in a row (`FOLLOW_UPS_WITHOUT_WAKE`). A video or a television that talks during a conversation fills the window with its sentences, and Jarvis answers them.

The voice chain gives the core a transcript, its language and its end, nothing about the speaker: no speaker model, no direction of arrival. Home Assistant's Assist, whose users reopened the microphone after every answer, reports the same loop of answers to a television ([community thread](https://community.home-assistant.io/t/continue-conversation-automatically-on-home-assistant-voice-pe/829487)). The call rule `Addressing` reads a text past 200 characters as a flow of speech rather than a request (`REQUEST_CHARS`, [ADR-0080](ADR-0080-wake-by-transcript.md)).

A rule on the words of a reply (short, said to Jarvis with « tu », or taking up a word of the exchange) drops the user's own replies: a reply of more than 4 words, on a new point, without « tu », is how a person usually answers. Read against three exchanges (the weather, a timer, the time), 24 of the 56 sentences of the user's recordings carry none of these cues: all but 4 of those longer than 4 words.

## Decision

1. **In the window an answer opened, every transcript with a word is a request but a flow of speech** (`FollowUp::read`, `crates/jarvis-core/src/listen/follow_up.rs`): past 200 characters (`FLOW_CHARS`, the call rule's own bound), the transcript is `Flow`, ignored. The window a wake opens (« Jarvis », the shortcut, the push-to-talk key) hears a flow too, as the user just called, and so does every window for an utterance that cut Jarvis's voice (`voice.bargein`): it is said to him, however long the user goes on, and whatever of his voice the echo canceller left in it.
2. **What guards a conversation from a television is the bound of requests without « Jarvis »**: after 3 (`FOLLOW_UPS_WITHOUT_WAKE`), the window closes and the answer opens none, so a television starts 3 turns at most. No word list decides.
3. **A transcript with no word of a request is none, in any window** (`Empty`: nothing but sounds, « euh », « hmm »).
4. **The cue of a reply is logged, never acted on**: `Cue` says whether it is a direct command, read without an exchange, short (4 words or fewer, `REPLY_WORDS`), said to Jarvis (the second person singular, « can you », « please », a request's verb at its head), takes up a word of the last exchange (first 5 letters, `STEM_CHARS`, common words left out), or has none. The journal's line gives it with the transcript's words and characters, never its text (ENF-10), so the share of replies without a cue, and of a television's sentences with one, reads in the user's logs.
5. **A flow of speech is ignored without a trace on the conversation**: no turn, not counted among the 3 requests without « Jarvis », and the window keeps its end. When the window ended while it was said, Jarvis goes back to rest.

## Consequences

- The user answers Jarvis as one answers a person, with no cue and no name, for 3 requests in a row.
- A video or a television that talks in a follow-up window starts up to 3 turns, then Jarvis goes back to rest and « Jarvis » is needed again. A sentence past 200 characters starts none.
- Several voices are not told apart: there is no speaker model.
- The numbers (200 characters, 3 requests) are proposed: to be measured on real follow-ups and on videos, from the journal's lines.
- The model is not asked: a line in the system prompt is measured on the real model before it is kept (`crates/jarvis-core/AGENTS.md`), and a turn started to be dropped would show in the HUD.

## Sources

- Home Assistant community, [continued conversation after every answer](https://community.home-assistant.io/t/continue-conversation-automatically-on-home-assistant-voice-pe/829487).
- The call rule's bound: `REQUEST_CHARS` in `crates/jarvis-voice/src/wake/address.rs`, [ADR-0080](ADR-0080-wake-by-transcript.md).
