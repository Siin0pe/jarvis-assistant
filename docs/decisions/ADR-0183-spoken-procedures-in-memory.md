# ADR-0183: Spoken task procedures kept as a memory kind

- Status: Proposed
- Date: 2026-12-29
- Ticket: JAR-463
- Amends [ADR-0115](ADR-0115-long-term-memory.md) and [ADR-0057](ADR-0057-preferences-remembered-by-a-tool.md); adds an exception to [ADR-0084](ADR-0084-tool-permission-set-by-the-user.md) and [ADR-0030](ADR-0030-untrusted-sources-on-the-card.md)

## Context

Users want to teach Jarvis how to carry out a recurring task (« Retiens que, quand je te demande une fiche, tu fais d'abord un plan, puis tu ajoutes des exemples ») and refine it later, without editing code or plugin skills. Two options exist: personal Markdown skills listed in the prompt and read through `load_skill`, or a new kind of long-term memory item recalled alongside the request.

Measurements from JAR-470 on Qwen3.5-9B (`Q4_K_M`) showed that a procedure listed as a skill is opened only 6 times out of 24, whereas instructions placed directly beside the request are followed 31 times out of 36. At the same time, long-term memory already has storage, editing (`memory.update`), deletion (`memory.forget`, `memory.clear`) and the « Écoute et mémoire » settings screen.

## Decision

1. **A new memory kind, `MemoryKind::Procedure` (`"procedure"`), with an optional `task` field on `MemoryItem`.** `task` holds a short task name (at most `TASK_MAX_CHARS`, 80 characters, with at least one word); `content` holds the full steps, bounded as a preference (`PREFERENCE_MAX_CHARS`, 300 characters, and `MEMORY_ITEM_MAX_BYTES`, 400 bytes for the task and the steps together, so four recalled procedures stay within the system prompt's budget). One procedure is kept per task: teaching the same task again (ignoring case, accents and plural `s`/`x`, `same_task`) replaces its steps and search entry in place inside one `Immediate` SQLite transaction (migration 6 adds the nullable `task` column and partial index `memory_by_procedure_task`). Two procedures for different tasks may share the same steps; editing one in place (`memory.update`) is never refused as a duplicate of another task.
2. **One core tool, `memory.remember`, with an optional `task` argument.** Omitting `task` keeps a preference; setting `task` keeps or replaces a procedure. Keeping one tool avoids splitting model choice and keeps the longest system prompt within the 2,500-token budget (`docs/rules/numbers.md`).
3. **A confirmation card every time, with no « toujours », whatever the tool's permission.** A procedure changes how Jarvis behaves on future tasks, so `permissions/untrusted.rs` forces a card showing both the task name and the full steps (`PermissionReason::SensitiveSetting`, `AlwaysOffer::Never`), even when `memory.remember` is set to « Toujours » (exception to ADR-0084). Its « oui » is given on screen only (`PermissionRequest.spoken_yes` is false): Jarvis names the task and never says the steps, which the model may have misheard or rewritten. The sentence that taught it is not kept as a past request, so a procedure refused, corrected or forgotten is not followed from it. A « Jamais » rule on `memory.remember` is still honoured and refuses the call without a card.
4. **Refused without a card after text from outside in the same turn.** If the turn read any untrusted output (`facts.untrusted_sources` non-empty, ADR-0030), `memory.remember` with a non-null `task` is refused before any card is opened: neither creating nor modifying a procedure is allowed after reading a web page, e-mail or file, so a distracted « oui » cannot rewrite Jarvis's behaviour.
5. **Recalled automatically when every word of `task` appears in the request.** `task_words_match` compares words folded for case, accents and plural `s`/`x`. Matching procedures are recalled ahead of preferences and past requests within `RECALL_K` (4), and placed in `ChatMessage::Context` under their own heading telling the model to follow their steps (`agent/prompt/this_request.rs`). Non-matching procedures are never recalled by FTS5 content words.
6. **Same settings screen, no item-count ceiling.** Procedures appear in « Écoute et mémoire » with their task heading above their steps, where the user can read, edit in place, forget or erase them with « Tout effacer ». Because procedures are never listed in the system prompt, no count ceiling is needed; only matched ones enter `RECALL_K`.

## Consequences

- Teaching, updating, recalling, editing and clearing a procedure reuse the existing `MemoryStore` port, `Memory` locking/generation rules and settings screen.
- `PROTOCOL_VERSION` goes to 86 (`MemoryKind::Procedure` and optional `MemoryItem.task`).
- Correcting a procedure by voice replaces its whole steps (the model restates the full steps); partial edits are also available in « Écoute et mémoire ».
- Remembering working public API sources automatically (JAR-470) stays out of scope for its own ticket; files attached to a request, a pasted image among them (ADR-0126), are opened through untrusted file-reading tools before the model's first step, so they populate `untrusted_sources` and refuse procedures as well. Pasted text goes into the typed request and counts as the user's own words: the card, which shows the full steps, is its guard.

## Alternatives considered

- **One Markdown file per personal skill in the data folder, read via `load_skill`.** Requires a second store and screen, violates core disk isolation (ADR-0023) without a new port, and is rarely opened by the local 9B model (6/24 in JAR-470).
- **Warning only on the card after text from outside.** A distracted « oui » would persist injected instructions across future conversations (ADR-0030).

## Sources

- [ADR-0023](ADR-0023-core-without-system-access.md), [ADR-0030](ADR-0030-untrusted-sources-on-the-card.md), [ADR-0057](ADR-0057-preferences-remembered-by-a-tool.md), [ADR-0084](ADR-0084-tool-permission-set-by-the-user.md), [ADR-0115](ADR-0115-long-term-memory.md).
- JAR-463 (ticket and 2026-12-22 measurement note from JAR-470).
