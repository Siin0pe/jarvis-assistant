# ADR-0036: Session manager

- Status: Accepted
- Date: 2026-12-06
- Tickets: JAR-9, JAR-106, JAR-15

## Context

The spec asks the core to keep the conversations (EF-15: "L'historique des conversations est conservé en local et consultable"), to keep one across a pause (EF-26: "l'écoute s'arrête mais la conversation est conservée ; le prochain appel la reprend") and to close it on a stop (EF-27: "l'écoute s'arrête et la conversation est close ; le prochain appel en ouvre une nouvelle"). The technical spec gives the `SessionManager` « Sessions, pause / reprise / clôture, historique, résumé au-delà du budget de contexte » (§6.2) and, in its class diagram, « `SessionManager --> MemoryStore` : extraction à la clôture »; step 7 of a turn is « `turn.ended` publié avec les latences ; plugins `turn.after` notifiés ; session persistée ». Until now the orchestrator kept the session in memory (ADR-0016, point 7), `jarvis-storage` could only save a whole session (`Database::save_session` rewrites every turn), and each turn copied the whole session into the engine's `TurnContext` (ADR-0015, ADR-0016's consequences).

## Decision

1. **A port, `SessionStore`, in `jarvis-protocol`**: `save_turn(session, turn)`, `load_session(id)`, `list_sessions(query)`. `jarvis-storage`'s `HistoryStore` implements it over `jarvis.db`, one connection behind a `parking_lot` mutex; `Jarvis::assemble` wires it. The core holds no SQL and does not depend on `jarvis-storage` (ADR-0012, ADR-0015). Its blocking calls run on tokio's blocking pool. `HistoryQuery`, `HistoryPage`, `SessionHead` and a `PageSize` that only holds 1 to `HISTORY_PAGE_MAX` sit in the protocol's `history` module with `HistoryCursor` and `SessionSummary`.
2. **One turn per write.** A turn is recorded when it ends, and again when its first word is heard after its end. `Database::save_turn` updates the session's row (profile, last activity; the preview is set when the session is created, from its first turn) and writes that one turn with `INSERT … ON CONFLICT (id) DO UPDATE`: a new turn goes after the session's last one, a known turn keeps its place, and a turn never moves to another session. A conversation of 50 turns no longer rewrites 50 turns at each turn. `save_session` stays for a whole session.
3. **Writes off the turn's way, in order, with no queue size to choose.** The `SessionManager` (`jarvis-core/src/sessions.rs`) keeps the waiting writes one per turn, a newer version of a turn replacing the waiting one in place, and one task writes them in order, then ends; it holds no lock across a write. There are never more waiting writes than the session's turns. A slow or locked database (the CLI holding it, 5 s busy timeout) never delays a turn, its interruption or the voice. A failed write is logged with the turn's id and the turn stays in memory. A turn is recorded under the session's lock, so a first word heard just after a turn's end can never be overtaken by the older version. `flush` waits for the writes asked before it; `Jarvis::stop` closes the session and flushes, so the last answer survives the window's closing.
4. **Pause and stop.** A pause (`listen.pause`) keeps the session as it is: the next request continues it, and the model reads its turns. A stop (`listen.stop`, and the end of Jarvis) closes it: the running turn is interrupted as by « stop » (its partial answer recorded), then a new session opens, on the active profile, for the next request. A session with no turn leaves nothing in the history. The orchestrator owns the session, as before, and `close_session` replaces it while holding the running turn's lock, so no turn starts between the two. The listening state machine (JAR-106) will call these and publish `listen.state`.
5. **History commands.** `history.list` refuses a page size outside 1 to 100 (`invalid_argument`) and pages with the cursor of JAR-69. `history.get` returns the open session as it stands, its running turn included, or a recorded one, and `unknown_session` otherwise. A database that cannot be read gives the new `CommandError::HistoryUnavailable`, without the reason, which goes to the log (`PROTOCOL_VERSION` 8).
6. **The engine reads the past turns without a copy.** `TurnContext::session: Session` becomes `history: Vec<Arc<Turn>>`, the turns before the current one. The orchestrator keeps the session's turns as `Arc<Turn>` (`OpenSession`): starting a turn copies one pointer per past turn, not their text, tool results and images. A turn is changed with `Arc::make_mut`, which copies it only while an engine still reads it (a first word heard after its end, while the next turn runs). This supersedes ADR-0015's « the session by value » and closes ADR-0016's consequence on that copy.
7. **A turn ends through `Turn::end`**, which refuses to end a turn twice or to « end » it as running or waiting (`TurnError`), instead of assignments scattered in the orchestrator (review of 2026-12-04). The pause of a turn for a card (`waiting_permission`) is not set by the gate today, so it has no method yet.
8. **No summary at the close.** The ticket's « résumé à la clôture » is not in the spec: the spec's summary is the history « résumé au-delà du budget de contexte » (§6.2, §6.3, 24,000 of 32,768 tokens), which happens during a conversation and needs a model call and a token count; the « résumé automatique » of the history is lot L2. Extracting memories at the close belongs to the `MemoryStore` (JAR-10). Both are left to their tickets.

## Consequences

- The history survives a restart: each start opens a new session, and the past ones are listed and read from `jarvis.db` (`the_history_survives_a_restart`).
- A turn interrupted by a crash before its end is not recorded: the record is made at its end (step 7 of the spec).
- `Session` stays the protocol's shape for `history.get` and the store; only the engine's context changed. A plugin engine of another process would still receive owned turns: `Arc` stays inside the core's process.
- The spec's DCD names `persist`, `open` and `resume` on the `SessionManager`; here persisting is per turn, opening is implicit (a session opens with Jarvis and after each close), and resuming is the absence of a close.

## Sources

- Project specification (Linear, « Jarvis — Cahier des charges technique et DCD »), EF-15, EF-26, EF-27, §6.2, §7; « Cahier des charges v2 », §9.1 (lot L2).
- JAR-9's comments of 2026-12-04 (port, transitions as methods, `Arc<Session>`) and 2026-12-05 (one turn per write).
- [SQLite UPSERT](https://www.sqlite.org/lang_upsert.html): `ON CONFLICT … DO UPDATE … WHERE`.
- [`Arc::make_mut`](https://doc.rust-lang.org/std/sync/struct.Arc.html#method.make_mut): clones the inner value only when other pointers exist.
- [tokio `watch::Receiver::wait_for`](https://docs.rs/tokio/latest/tokio/sync/watch/struct.Receiver.html#method.wait_for): checks the current value, then each change.
- [ADR-0012](ADR-0012-local-storage.md), [ADR-0015](ADR-0015-agent-loop-ports-and-guards.md), [ADR-0016](ADR-0016-orchestrator-and-event-bus.md).
