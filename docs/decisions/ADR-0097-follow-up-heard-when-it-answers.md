# ADR-0097: A follow-up window hears only what answers the conversation

- Status: Proposed
- Date: 2026-12-14
- Tickets: JAR-388

## Context

After each answer, Jarvis listens 20 s without « Jarvis » (`followUpMs`, [ADR-0083](ADR-0083-rest-and-pause-on-request.md)). Whatever transcript comes in that window is a request, up to 3 in a row (`FOLLOW_UPS_WITHOUT_WAKE`). A video or a television that talks during a conversation fills the window with its sentences, and Jarvis answers them.

The voice chain gives the core a transcript, its language and its end, nothing about the speaker: no speaker model, no direction of arrival. Home Assistant's Assist, whose users reopened the microphone after every answer, reports the same loop of answers to a television ([community thread](https://community.home-assistant.io/t/continue-conversation-automatically-on-home-assistant-voice-pe/829487)). The call rule `Addressing` already reads a text past 200 characters as a flow of speech rather than a request (`REQUEST_CHARS`, [ADR-0080](ADR-0080-wake-by-transcript.md)).

## Decision

1. **In the window an answer opened, a transcript is read against the conversation's last exchange** (`FollowUp::read`, `crates/jarvis-core/src/listen/follow_up.rs`), the request and the answer of the last turn that answered. The window a wake opens (« Jarvis », the shortcut, the push-to-talk key) hears every transcript, as the user just called.
2. **A flow of speech is never a reply**: past 200 characters (`FLOW_CHARS`, the call rule's own bound), the transcript is `Flow`.
3. **A reply answers when it is short, speaks to Jarvis or takes up the exchange**: 4 words or fewer (`REPLY_WORDS`: « et demain ? », « le deuxième »); the second person singular (« tu », « toi », « t'as »), « can you », « please », or a request's verb in the imperative at its head (« mets », « ouvre », « send »), after « et », « alors », « ok »; or a word of 5 letters or more shared with the exchange, compared on its first 5 letters (`STEM_CHARS`), the language's common words left out. Anything else is `Unrelated`. « vous » and the imperative said to an audience (« abonnez-vous ») are not cues: a video speaks that way.
4. **A direct command always answers** (« merci », « stop », « oui »), read before the rule. Without an exchange (a new conversation asked by voice), a transcript that is not a flow answers.
5. **A transcript from elsewhere is ignored without a trace on the conversation**: no turn, not counted among the 3 requests without « Jarvis », and the window keeps its end. The log says it was ignored and why (`Flow`, `Unrelated`), never the text (ENF-10). When the window ended while it was said, Jarvis goes back to rest.

## Consequences

- A video's sentences, said to its audience about its own subject, start no turn in a follow-up window. The bound of 3 requests stays as the guard behind the rule.
- A request on a new subject in a follow-up window, said without a cue (« C'est quoi la capitale de l'Australie ? »), needs « Jarvis »: the rule trades it for the video. A user who says « vous » to Jarvis needs a cue or the name too.
- Several voices are not told apart: there is no speaker model. A video that says « tu », starts with a request's verb, or talks about the subject of the exchange still passes, short sentences too.
- The numbers (200 characters, 4 words, 5 letters) are proposed, from no measure: the tests are fake transcripts of videos and replies (`listen/follow_up/tests.rs`). To be measured on real transcripts of follow-ups and videos, with the share of real requests lost.
- The model is not asked: a line in the system prompt is measured on the real model before it is kept (`crates/jarvis-core/AGENTS.md`), and a turn started to be dropped would show in the HUD.

## Sources

- Home Assistant community, [continued conversation after every answer](https://community.home-assistant.io/t/continue-conversation-automatically-on-home-assistant-voice-pe/829487).
- The call rule's bound: `REQUEST_CHARS` in `crates/jarvis-voice/src/wake/address.rs`, [ADR-0080](ADR-0080-wake-by-transcript.md).
