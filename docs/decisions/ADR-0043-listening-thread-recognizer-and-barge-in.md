# ADR-0043: The listening thread runs the recognizer, the echo canceller and the echo filter; barge-in comes from the text

- Status: Proposed
- Amended by: [ADR-0157](ADR-0157-card-answered-by-voice.md): over an open card, a barge-in stops the voice only (point 4)
- Amended by: [ADR-0197](ADR-0197-the-name-heard-is-enough.md): a text that says the name is the call and the request whole, a mention included (points 4 and 6)
- Date: 2026-12-06
- Ticket: JAR-111 (parent JAR-16)
- Supersedes: in [ADR-0038](ADR-0038-voice-service-client.md), point 6 (an utterance handed whole to a `Transcriber` at its end); in [ADR-0036](ADR-0036-echo-cancellation-aec3.md), the consequence that speech detected through the canceller stops the answer

## Context

JAR-110 left the listening thread with speech detection only: `SystemVoice` gave no recognizer, so no `voice.final` reached the core, and nothing sent `voice.bargein`. The parts existed: the streaming recognizer `StreamingTransducer` (Nemotron, JAR-96, [ADR-0034](ADR-0034-voice-models.md)) with its `Endpointer` (JAR-97), the `EchoCanceller` and its `EchoTap` (JAR-103), and the `EchoFilter` (JAR-104). JAR-111 routes the voice's events to the orchestrator and the `ListenController`; without these parts in the thread there is neither a request nor a barge-in to route.

The recognizer streams: it is fed as the microphone is read and gives partial text, so the whole-utterance `Transcriber` of ADR-0038 did not fit it.

ADR-0036 expected speech detected during Jarvis's voice to stop it. What AEC3 leaves of its voice still reaches the speech detector, all the more in the first seconds while the canceller converges (median ERLE 9.8 dB after 3 s at 300 ms of delay, [research/echo-bench.md](../research/echo-bench.md)): a barge-in on speech alone would let Jarvis cut itself.

## Decision

1. **The listening thread holds the chain**: microphone, `EchoCanceller` (when a voice runs; `CoreSettings::echo_cancellation` turns it off), `SpeechDetector` and `Hearing`: the `Endpointer` over the recognizer, and the `EchoFilter`. The speaker's output goes through an `EchoTap` whose reference the canceller reads (30 s of buffer, proposed: the longest sentence handed to the output at once).
2. **The recognizer loads first thing on the listening thread** (`ListeningParts::recognizer`, a loader): `StreamingTransducer::load` raises the thread that calls it, as ADR-0035 requires. A model not installed leaves an utterance detected only, with a warning; typing works.
3. **The recognizer is fed from a speech start**, with the 1.2 s the detector kept before it, until the `Endpointer` ends or drops the utterance: nothing runs between utterances (ENF-02). It is fed while a transcript is a request (the conversation is `Active` in `Listen` mode, or the push-to-talk key is held) and while Jarvis's voice sounds, whatever the state (EF-05).
4. **Barge-in comes from the text**: while Jarvis's voice sounds (from `tts.started` to `tts.ended`), the first text of an utterance that the `EchoFilter` judges the user's sends `voice.bargein`, once per utterance. The listening thread then stops the `Speaker` itself, without waiting for the core, which only cancels the turn, or keeps it when a card is open (JAR-651): a busy core never delays the silence. The event goes before the stop, so the core never reads the `tts.ended` of a cut answer first. Its own echo neither cuts it nor becomes a request. What AEC3 leaves of the voice keeps the detector in one utterance while it sounds, so the user's words often follow its echo in the same text: once words of an utterance are judged echo, only the words after them are judged; « stop » or the name among them cuts the voice at once, and other words once more than `SHORT_PHRASE_WORDS` of them are not Jarvis's, so one word of his misheard does not. Those words alone are the request, or the call read by `Addressing`. The filter learns each sentence from `VoiceLink::speak`, the voice's start and end from the speaker's `tts.started` and `tts.ended`, and a turn that never sounded from `VoiceLink::end_turn`.
5. **`voice.final`** is sent when the `Endpointer` ends an utterance judged the user's while the gate is open; a released push-to-talk key ends it at once (`Endpointer::finish`).
6. **The wake is read in the transcript** ([ADR-0080](ADR-0080-wake-by-transcript.md)): in the `Listen` mode, whatever the conversation's state, the speech the detector finds is transcribed, and `Addressing::read` (JAR-95) tells a call, which sends `voice.wake` then its request as `voice.final`, from a mention or a doubt, which open nothing (EF-25). A call opens a conversation at rest, and the listening window again during one (JAR-107). Without the recognizer's model, the shortcut still wakes Jarvis.

## Consequences

- A barge-in comes with the recognizer's first word, not with the first speech: Nemotron decodes in chunks of 1.12 s, so a voice over Jarvis cuts it about 1 to 2 s after it starts. The listening thread silences it then (§6.1), and the core ends the turn within 200 ms (§6.2), tested end to end on the fake voice.
- One word the filter does not find in what Jarvis said is enough to cut it (a short phrase is echo only when all its words are its own, JAR-104): a word misheard in its echo can still cut it; the canceller keeps that rare.
- The recognizer runs on the listening thread: while it decodes a chunk the microphone waits in its 1 s ring (ADR-0038).
- The language of a partial text is not known: it is judged in the language of what Jarvis said.

## Sources

- JAR-111, JAR-16 (Linear); spec §6.1, §6.2, EF-05, EF-25, ENF-02, ENF-10.
- [ADR-0034](ADR-0034-voice-models.md), [ADR-0035](ADR-0035-speech-engine-voices-and-priority.md), [ADR-0036](ADR-0036-echo-cancellation-aec3.md), [ADR-0038](ADR-0038-voice-service-client.md); [research/echo-bench.md](../research/echo-bench.md).
