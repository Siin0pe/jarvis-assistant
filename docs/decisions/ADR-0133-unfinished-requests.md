# ADR-0133: A request that stops in the middle of a sentence waits longer, and its rest is joined to it

- Status: Proposed; point 1 superseded by [ADR-0205](ADR-0205-silence-alone-ends-a-sentence.md), points 5 and 8 amended by [ADR-0213](ADR-0213-card-answered-by-exact-yes-or-no.md), points 2 to 8 superseded by [ADR-0224](ADR-0224-a-sentence-is-never-joined-to-the-last.md)
- Date: 2026-12-24
- Tickets: JAR-423
- Completes: [ADR-0034](ADR-0034-voice-models.md) (point 1, the 800 ms that end an utterance), [ADR-0016](ADR-0016-orchestrator-and-event-bus.md) (what `voice.final` starts)

## Context

An utterance with text ends after 800 ms of silence. A user who looks for a word stays silent longer, so the model answers « Mets un minuteur de » and the rest becomes a second request. A longer silence for everyone would slow every answer against ENF-01: the bench kept 800 ms for that reason ([stt-bench.md](../research/stt-bench.md)).

Nemotron gives no sign that a sentence is over: it seldom writes a final punctuation mark, on finished sentences as on cut ones, and it often leaves « euh » out.

## Decision

1. **The last word decides the silence.** `Endpointer` waits 2 s (`EndpointSettings::unfinished_silence`) instead of 800 ms when the text ends on a hesitation (« euh », « ben », « donc ») or on a word that calls for another (« le », « de », « et », « à »), from one short list per language (`stt/endpoint/unfinished.rs`). Any other text keeps 800 ms. An order of one verb and its pronoun, and nothing else (« ouvre-le », « éteins-les », « oui, supprime le »), is whole and keeps 800 ms (`is_whole_order`; on synthetic French, none of 264 orders said in one breath with a noun was cut by it, [stt-bench.md](../research/stt-bench.md), « An order that ends on its pronoun »). The recognizer's own 800 ms rule does not change: it ends a segment, and the endpointer joins the segments.
2. **The rest of a closed request is joined to it by the core.** `voice.final` carries when its speech started (`speech_start_ms`). When that is within 3 s of the last spoken turn's start and before the first text of its answer, the transcript is added to that turn's request: the turn is interrupted if it still runs, and a new one starts with the whole request (`orchestrator/continuation.rs`). A short answer written to its end while the user went on speaking is replaced too. This covers the word cut in its middle (« à com »), which no list can tell. A user who hesitates often begins the sentence again: a rest that says the whole start again is the request by itself, the last word of the start perhaps cut in its middle (« t'as dé », `joined`). A part of the start said again is kept, as it may be meant (a number said twice); a start that is only a number, said again, is not.
3. **A rest is heard even when its request closed the listening window**, and does not count towards the 3 requests heard without « Jarvis »: it is the same request. A request takes 3 rests at most, so a television cannot lengthen it for ever.
4. **What is never joined**: a direct command (« stop »), but for the words of point 8 with no card open, and what is said after one, after « Jarvis », the listening shortcut or the push-to-talk key, or after a turn cut by hand; the rest of a turn that called a tool (a second turn would do it again) or failed, and what is begun once its card asked (point 8); and anything said after a typed request.
5. **A rest that takes the request back replaces it.** « Non, plutôt dans vingt minutes » opens on a word of correction (« non », « laisse », « attends », « en fait »…, one short list per language in `continuation.rs`), or is a short refusal (« ne le supprime pas », `Refusal`): it starts a turn of its own, and the model reads the request it corrects in the history. Joined, the model did both one time in five ([stt-bench.md](../research/stt-bench.md), « What the model makes of a joined request »).
6. **The model never reads a start that was joined**: the turn stays in the user's history, and neither the next requests nor the memory read it (`OpenSession::context`).
7. **A rest outside the listening window is nothing by itself.** When the turn it goes on with calls a tool before it is replaced, the rest is dropped, and that turn stays stopped if the call came while it was being stopped; inside the window, it is a request of its own (`Orchestrator::start_rest`). The turn is closed without waiting for its engine ([ADR-0165](ADR-0165-non-blocking-turn-interruption.md)), and records no late call, so before anything is joined to it the core waits for that engine to end, 200 ms at most (§6.2, `settle_calls`): a call it tells meanwhile, or an engine that does not end, counts as a tool called.
8. **An answer to a card with its step** ([ADR-0157](ADR-0157-card-answered-by-voice.md)) does not wait longer (point 1). With no card open, such words go on with the request as any other rest: « le fichier notes.txt… tu peux le supprimer ». A card counts as an answer (`Shared::opens_card`): what the user begins to say after it answers it, and what they were already saying is joined to the request, whose card the whole request replaces. A « oui », a refusal or the card's own step that the listening window hears still goes to the card, by the rules of ADR-0157.
9. The start of speech is `speechStartMs` of `voice.final`, in the protocol since version 76 (ADR-0157). It has none when the speech opened on Jarvis's own voice: that speech is joined to nothing.

## Consequences

- « Ouvre la… », then « … porte » after more than 800 ms, is two utterances, as before this decision: the recognizer writes « ouvre le » with the hyphen too, so the order and the cut sentence look the same. The core joins them within the 3 s of point 2, unless the model has answered or called a tool meanwhile.
- A longer request that ends on a pronoun (« prends le fichier et ouvre-le ») is answered 1.2 s later. So is one that ends on a lone « E » (« vitamine E »), which is how it often writes « euh ».
- On synthetic French with a pause of 1.1 to 2 s in the sentence, 19 requests of 30 reach the model whole, against 2, and the median delay of finished sentences does not move ([stt-bench.md](../research/stt-bench.md), « A sentence cut by a hesitation »). Spontaneous speech is not measured: 2 s and 3 s stay proposed until it is.
- The interrupted turn stays in the history the user sees, with the start of the request alone. That it was replaced is not recorded: once the conversation is resumed from the history, the model reads it again.
- With the medium and heavy recognition models, the second pass reads the whole audio of a request the endpointer held (point 1), up to its 8 s. For a request joined by the core (point 2), each part was read on its own.
- A rest that is a direct command by itself runs as one: « mets la musique en… » then « pause » pauses listening.
- Another person who speaks within those 3 s, before the answer, is joined to the request, and so is a second request (« quelle heure est-il », « ouvre la calculatrice »): the models then did what was asked. Without the join, the second sentence replaced the first.
- A correction that opens on no listed word (« à Paris, je veux dire ») is joined, and the model may do both.
- Once Jarvis is back to rest or paused, a rest is another voice (EF-25).
- « Supprime le… » or « oui, supprime le… », then « … dossier Photos » after more than 800 ms, accepts an open card that deletes, as before this decision.

## Rejected

- **A turn-detection model** (LiveKit's turn detector, Pipecat's Smart Turn): one more model on every pause for a processor the recognizer already fills on the reference machine. To look at again if the lists prove too coarse on real speech.
- **1.2 s for every text**: 0.4 s more on every answer ([stt-bench.md](../research/stt-bench.md)).
- **Marking the turn at `voice.speech_start`**: a cough sets the mark too, and the next request, said much later, would be joined to the wrong one. The start of the utterance that gave the text is exact.
- **Interrupting the turn as soon as speech starts**: a cough would lose the request.

## Sources

- JAR-423, and the measures of [stt-bench.md](../research/stt-bench.md).
- The turn-detection models left out: [LiveKit's turn detector](https://docs.livekit.io/agents/logic/turns/turn-detector), [Pipecat's Smart Turn](https://github.com/pipecat-ai/smart-turn).
