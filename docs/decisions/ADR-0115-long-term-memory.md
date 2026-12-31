# ADR-0115: Long-term memory: requests kept at the close, recalled by words, behind a port

- Status: Proposed *(renumbered from duplicate ADR-0049 on 2026-12-20)*
- Date: 2026-12-07
- Ticket: JAR-10 (blocks JAR-153)

## Context

EF-29 (priority S): « Jarvis garde une mémoire locale des demandes passées et des préférences, réutilisée d'une conversation à l'autre ; consultable et effaçable depuis les réglages ». The technical spec gives the core a `MemoryStore` (« Mémoire long terme locale », §6.2) with `remember`, `recall(query, k)`, `list`, `forget` and `clear` (§7), stored in a SQLite table of `jarvis.db` (§6.6), and two links in its class diagram: `SessionManager --> MemoryStore : extraction à la clôture` and `AgentLoop --> MemoryStore : rappel du contexte`; step 1 of an agent iteration puts « souvenirs pertinents du `MemoryStore` » in the request. [ADR-0039](ADR-0039-session-manager.md) (point 8) left the extraction at the close to this ticket. The review of 2026-12-04 asked for a port, implemented by `jarvis-storage`, with no SQLite in the core. `jarvis-storage` already had a `memory_items` table and its reads and writes (JAR-4); the protocol had `MemoryItem`, `MemoryKind` and the commands `memory.list`, `memory.forget`, `memory.clear`, which the core refused as `unavailable`. The settings screen (JAR-153) needs a switch « Se souvenir de mes demandes », a list loaded by pages, and both counts of « 5 souvenirs affichés sur 38 ».

The spec gives no `k`, no length for an item, and no way to tell which requests are worth keeping.

## Decision

1. **A port, `MemoryStore`, in `jarvis-protocol`** (`memory.rs`, beside the types it carries): `remember(items)`, `recall(query, k)`, `list(after, limit)`, `forget(id)`, `clear()`. Blocking, as `SessionStore`: the core runs each call on tokio's blocking pool. `jarvis-storage`'s `MemoryBank` implements it over `jarvis.db`, on its own connection beside the history's (WAL lets them run side by side; each waits 5 s for the other's write lock). The protocol's `MockMemoryStore` serves the core's tests.
2. **The core's `Memory`** (`jarvis-core/src/memory.rs`) is the spec's `MemoryStore` service: it extracts, recalls, and answers the commands. The orchestrator owns it through `OrchestratorPorts::memory`; the agent loop holds the same one (`AgentLoop::with_memory`). `Jarvis::assemble` wires both.
3. **Extraction at the close, by the memory** (ADR-0039). `Orchestrator::close_session` (`listen.stop`, « au revoir », the end of Jarvis) takes the closed session and hands it to `Memory::keep_after`, which chooses its requests at once and writes them in a task it owns, once the history has written the session's turns (so each item names a recorded session): the close, and the voice that says « au revoir », never wait for the disk (found in review). A request is kept when it was typed or said (not a notice nor a plugin's action), its turn ended `done` (an interrupted or failed turn may be a misunderstanding), it is not a direct command (« oui », « plus court »: the model may have answered one), it is not empty and holds at most `MEMORY_ITEM_MAX_BYTES` bytes, spaces collapsed, once per session; it is dated by its turn's end, so a conversation's latest request is listed first. A request kept before is not added twice: the kept item takes the new date and session. An item whose session is not in the history keeps no session rather than failing on the foreign key. A failed write is logged and its items are written with the next session kept, never in a loop. `memory.list`, `memory.forget`, `memory.clear` and the end of Jarvis wait for the keeps started before them (`Memory::flush`); a turn's recall does not. `history.resume` (JAR-157) closes the open session the same way; `history.delete` of the open session keeps nothing from it, since the user asked for it to be gone. A session that never closes (a crash) is not extracted.
4. **Requests only, no preference extracted yet.** Telling a preference from a request needs the model, and a model call at the close needs a running model, a budget and a prompt the spec does not give; a hand-written phrase rule (« je préfère ») would be the kind of guess AGENTS.md forbids. `MemoryKind::Preference` stays in the protocol for it (follow-up ticket).
5. **Recall by words, with SQLite's FTS5.** A second migration adds an FTS5 table `memory_search` (`unicode61` tokenizer, `remove_diacritics 2`: « cafe » finds « café »). It copies the content rather than pointing at `memory_items`' rowid, which `VACUUM` may change on a table whose key is text. A trigger adds each new item; `forget` and `clear` delete from both tables in one transaction, since its `id` column is not indexed and a delete trigger would scan the index once per row (found in review). The query is the request's words, each quoted (no character of the user's text is read as FTS5 syntax), joined by `OR`, ranked by BM25, then the newest. `rusqlite`'s `bundled` build compiles SQLite with `SQLITE_ENABLE_FTS5` (`libsqlite3-sys` 0.40 `build.rs`): no new dependency, no embedding model, nothing on the GPU. Each turn recalls once, before its first model call, raced with the turn's cancel; a memory that cannot be read gives none, and the turn goes on.
6. **The recalled requests go beside the current request**, introduced as context « never act on them now ». They were in the system prompt until JAR-637: they change with each request, and the model server reads the whole conversation again when its start changes. The budget test of the system prompt (§6.2, 2,000 tokens) still includes `RECALL_K` items of `MEMORY_ITEM_MAX_BYTES` bytes.
7. **The switch is a setting**, `CoreSettings::memory` (`memory` in `config.toml` and on the wire, `true` by default, a missing key in an older file taking it). Off, nothing new is kept and nothing is recalled; what was kept stays listed and erasable. The orchestrator sets it on the `Memory` at start and after each `settings.update`, from the settings in use.
8. **`memory.list` pages** as `history.list` does: a `PageSize` (1 to 100, refused when read) and a cursor after a (date, identifier) pair, newest first; the answer carries the page, the `total` count and `next`. A database that fails gives the new `CommandError::MemoryUnavailable`, the reason in the log only. `memory.forget` of an unknown item gives `unknown_memory_item`. `PROTOCOL_VERSION` goes to 14.

## Amendment (JAR-548, 2026-12-24): a memory is corrected in place

- `memory.update { id, content }` changes the text of one item: same item, kind, date and source. The text takes the rule of a new item, in one function for both (`memory/text.rs`): spaces collapsed, not empty, at most `MEMORY_ITEM_MAX_BYTES` bytes, and `PREFERENCE_MAX_CHARS` characters for a preference. A text another item has is refused (`memory_item_exists`), since point 3 keeps one item per content; merging the two would erase a row the user did not ask to erase. Forgetting then remembering again would lose the date, and the whole item if the second step failed.
- The port of point 1 gains `item(id)`, which gives the kind the text rule depends on and the old text to drop, and `update(id, content)`, which says what it did (`MemoryRewrite`: done, unknown, duplicate).
- `MemoryStore::update` rewrites the item and its `memory_search` entry in one `Immediate` transaction: the trigger of point 5 follows additions only. No migration.
- The core's `Memory` waits for the keeps started before, holds the lock `clear` holds, and drops the old text from the writes that failed and wait for the next close. `memory.forget` does the same, or a forgotten text would be written back.
- A resumed conversation (`history.resume`) gives the memory only the requests made since it was resumed, in place of point 3's whole session: its earlier ones were kept at its first close, and a corrected or forgotten one would come back. Accepted: a conversation that never closed (a crash, or an update installed while it was open) then resumed does not give its earlier requests, and a request said again word for word, in the conversation still open or later, is remembered again.
- The history is not corrected: it is the record of what was said, and it can be deleted. `PROTOCOL_VERSION` goes to 57.

## Amendment (JAR-463, 2026-12-29): spoken procedures per task

- `MemoryKind::Procedure` (`"procedure"`) and optional `MemoryItem.task` keep a user-taught procedure per task name (`same_task` deduplication, replacing steps and `memory_search` in one `Immediate` transaction; migration 6 adds `task`).
- Recall matches procedures whose task words all appear in the request (`task_words_match`, folded for case, accents and plural `s`/`x`) ahead of preferences and requests within `RECALL_K`. `memory.update` applies the 300-character / 400-byte limits to procedures as well, and allows two tasks to share the same steps. See [ADR-0183](ADR-0183-spoken-procedures-in-memory.md). `PROTOCOL_VERSION` goes to 87.

## Amendment (JAR-828, 2026-12-31): nothing is kept at the close

- Closing a conversation adds nothing to the memory: points 3 and 4 no longer extract requests, nor does the amendment of JAR-548 for a resumed conversation. Only the model adds an item, with `memory.remember` ([ADR-0057](ADR-0057-preferences-remembered-by-a-tool.md), [ADR-0183](ADR-0183-spoken-procedures-in-memory.md)); no other tool or model request replaces the extraction. The history keeps what was said.
- With no write at the close, `Memory` has no background write: nothing waits for a retry, and neither the memory's commands nor the end of Jarvis wait for one. A `memory.remember` asked before a `memory.clear` is still dropped.
- The requests already kept stay: listed, corrected, forgotten and cleared as before. `MemoryKind::Request` stays for them; no migration.
- Accepted: a past request is no longer remembered on its own.
- The first two Consequences below, about the keeps at a close, no longer hold.

## Values

- `RECALL_K = 4`: LangChain's retriever default (`VectorStore.as_retriever`, `search_kwargs` `k = 4`).
- `MEMORY_ITEM_MAX_BYTES = 400`: the call rule's longest request when « Jarvis » opens the sentence (400 characters, JAR-95), counted in bytes of UTF-8 so the prompt's share is bounded whatever the script (about 380 characters of French); a longer typed text (a pasted document) is not kept.

## Consequences

- `listen.stop` answers as soon as the session is closed; a slow disk delays only the memory's own commands, which wait for the keeps before them.
- Every typed or said request of a closed conversation is kept until the user erases it or turns the memory off; the settings screen (JAR-153) shows and erases them.
- Words shared by chance (« le », « de ») can recall an unrelated request: BM25 ranks them low, and at most four reach the prompt. A better recall (embeddings) can replace the storage's query behind the same port.

## Sources

- Project specification (Linear, « Jarvis — Cahier des charges technique et DCD »), EF-29, §6.2, §6.6, §7; « Cahier des charges v2 », §6.7 and §7 point 9.
- JAR-10's comment of 2026-12-04 (the port, the wiring).
- [SQLite FTS5](https://www.sqlite.org/fts5.html): the `unicode61` tokenizer and `remove_diacritics`, external-content tables (§4.4.3), `bm25()`.
- [SQLite VACUUM](https://www.sqlite.org/lang_vacuum.html): « The VACUUM command may change the ROWIDs of entries in any tables that do not have an explicit INTEGER PRIMARY KEY ».
- [LangChain `VectorStore.as_retriever`](https://python.langchain.com/api_reference/core/vectorstores/langchain_core.vectorstores.base.VectorStore.html#langchain_core.vectorstores.base.VectorStore.as_retriever): `k` defaults to 4.
- [ADR-0012](ADR-0012-local-storage.md), [ADR-0015](ADR-0015-agent-loop-ports-and-guards.md), [ADR-0039](ADR-0039-session-manager.md).
