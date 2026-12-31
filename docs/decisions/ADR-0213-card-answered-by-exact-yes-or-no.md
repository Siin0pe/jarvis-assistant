# ADR-0213: Only an exact « oui » or « non » answers a card by voice

- Status: Proposed; « merci » over a card superseded by [ADR-0219](ADR-0219-only-stop-yes-and-no-act-without-the-model.md); point 5 superseded by [ADR-0224](ADR-0224-a-sentence-is-never-joined-to-the-last.md)
- Date: 2026-12-30
- Ticket: JAR-825
- Amends: points 5 to 7 and 10 of [ADR-0157](ADR-0157-card-answered-by-voice.md), point 1 of [ADR-0190](ADR-0190-a-request-over-a-card-reads-it.md) and points 5 and 8 of [ADR-0133](ADR-0133-unfinished-requests.md)

## Context

[ADR-0157](ADR-0157-card-answered-by-voice.md) accepted a card with everyday words for yes and no: companions (« d'accord », « ok », « s'il te plaît »), repeated words, sixteen step verbs with their pronouns and negations (`DirectCommand::ConfirmStep`, `StepVerb`), words that count only over a card (`DirectCommand::over_a_card`), and short refusals (`Refusal`). The audit of 29 December counted five word lists and sixteen verbs that let the code decide whether the user agreed (L3e, L3d).

The developer decided on 30 December to remove them without a replacement or a measure: only an exact « oui » or « yes » accepts a card, only an exact « non » or « no » refuses it, and any other phrase is a request.

## Decision

1. **Only the word accepts or refuses.** `DirectCommand::Yes` keeps « oui » and « yes »; `DirectCommand::No` keeps « non » and « no ». The folding every direct command already applies (case, accents, punctuation, the assistant's name, hesitation sounds) stays. No other phrase accepts or refuses a card.
2. **The lists and verbs are removed.** `ConfirmStep`, `StepVerb` and its per-language forms, `over_a_card`, `Refusal` with its lists and companions, `Cards::confirm_step` and `SpokenAnswer::AnotherStep` are removed. `Cards::decide_open` keeps the button, the spoken « oui » and « non », the heard plans, `OnScreenOnly` and the untrusted-source checks.
3. **Anything else is a request.** With no interception before `DirectCommand::recognize`, a phrase other than the exact words follows the request-over-an-open-card path of [ADR-0190](ADR-0190-a-request-over-a-card-reads-it.md): the card closes, nothing runs, and the model reads the calls the card asked for.
4. **Echo and timing unchanged.** A « oui » whose speech ended before the card asked, began before it, or was heard during or within the echo ring of the question still answers nothing (`Said::asked_by`, `Said::asked_during`, `Spoken::may_echo`); the question heard whole, untrusted sources and a card answered on screen keep [ADR-0106](ADR-0106-spoken-yes-to-a-step-heard.md) and [ADR-0156](ADR-0156-spoken-yes-needs-the-whole-announcement.md).
5. **The continuation keeps its own lists.** `continuation::takes_back` no longer calls `Refusal`; only its per-language lists remain, so « ne le supprime pas » and « tu peux annuler » no longer take the request back.

## Consequences

- « vas-y », « d'accord », « ok », « oui, supprime-le », « annule » and other refusals no longer decide a card: they are requests, and the model reads them. A « oui » or « non » exact and the card's buttons still answer.
- `StepVerb`, `Cards::confirm_step` and `SpokenAnswer::AnotherStep` leave the core's public API; the test fake `FakeCards` and the other `Cards` implementations lose `confirm_step`.
- A card's summaries no longer need to start with a verb `StepVerb` knows; that test and the verb table go.
- The echo rule now sees fewer accepting words: an exact « oui » said over a question still counts for nothing, and after a cut or unsaid question it waits for the 500 ms ring.
- « Laisse tomber », a direct command that closes the follow-up window, leaves an open card as « merci » does instead of refusing it.

## Sources

- JAR-825; audit of 29 December 2026, L3d and L3e, and D7 of the ADR audit.
- [ADR-0106](ADR-0106-spoken-yes-to-a-step-heard.md), [ADR-0156](ADR-0156-spoken-yes-needs-the-whole-announcement.md), [ADR-0157](ADR-0157-card-answered-by-voice.md), [ADR-0190](ADR-0190-a-request-over-a-card-reads-it.md), [ADR-0133](ADR-0133-unfinished-requests.md).
