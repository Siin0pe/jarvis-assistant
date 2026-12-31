# ADR-0224: A sentence is never joined to the last one

- Status: Proposed
- Date: 2026-12-31
- Ticket: JAR-845
- Supersedes: points 2 to 8 of [ADR-0133](ADR-0133-unfinished-requests.md) point 5 of [ADR-0213](ADR-0213-card-answered-by-exact-yes-or-no.md), point 2 of [ADR-0205](ADR-0205-silence-alone-ends-a-sentence.md), point 5 of [ADR-0190](ADR-0190-a-request-over-a-card-reads-it.md), and the join in point 3 of [ADR-0195](ADR-0195-four-slots-and-a-short-intent-request.md) and point 4 of [ADR-0188](ADR-0188-stop-heard-while-jarvis-thinks.md)

## Context

The core joined speech that resumed within 3 s to the last request, and lists of words decided that a sentence corrected it instead (« non », « attends », « plutôt »…). The developer decided on 30 December to remove the lists and the corrections without a replacement or a measure.

## Decision

1. **Each sentence is a request of its own.** It stops the running turn, as any request does, and starts its own with the words as they were said. The core never sends the last request's words again.
2. **The model reads the last request in the history**, as any earlier one, and reads both.
3. **The listening window alone says what is heard.** A sentence said outside it is not heard because a request is still running.
4. **`voice.final` keeps `speechStartMs`**: an answer to a card reads it (point 9 of ADR-0133, [ADR-0157](ADR-0157-card-answered-by-voice.md)).

## Consequences

- A correction said after the fact is a new request.
- A sentence cut by a pause longer than the silence that ends it (800 ms, [ADR-0205](ADR-0205-silence-alone-ends-a-sentence.md)) reaches the model in two requests, and a word cut in its middle stays cut.
- After the last request heard without « Jarvis », the rest of its sentence is not heard.
- The second part of a change said over a card does not read what the card asked ([ADR-0190](ADR-0190-a-request-over-a-card-reads-it.md)): the card closed with the first part.
- A request begun before its card asked and heard after it closes the card with nothing run, and reads it.

## Rejected

- **Joining every sentence that resumes in time, without the lists**: a correction would be run with the request it corrects (one time in five, [stt-bench.md](../research/stt-bench.md)).
- **Asking the model whether a sentence corrects the last one**: the developer removes without a replacement.

## Sources

- JAR-845; audit of 29 December 2026, L6.
