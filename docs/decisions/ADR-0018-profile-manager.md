# ADR-0018: Profile manager

- Status: Accepted; the `load` of its `ProfileStore` port superseded by [ADR-0022](ADR-0022-composition-root.md) (the profiles are read once at start and given to `ProfileManager::new`); its `ConfigProfiles` became `ConfigStore`, one store for every record in `config.toml` ([ADR-0026](ADR-0026-voice-output-kept-in-config.md))
- Date: 2026-12-04
- Tickets: JAR-43, JAR-5, JAR-47
- Supersedes: in [ADR-0016](ADR-0016-orchestrator-and-event-bus.md), the `std` mutex of the orchestrator's state (point 8); extends point 4 of [ADR-0015](ADR-0015-agent-loop-ports-and-guards.md) to each skill file (point 9)

## Context

EF-12 asks to switch between the standard and the light model without losing the session. The JAR-5 design (section 6) gives the steps: refuse an unknown profile, end the running turn, restart the server on the new profile, then record `activeProfile` in `config.toml` and publish `profile.changed`; on failure, go back to the previous profile with a notice. At start, Jarvis runs the active profile, or the first one. The design places it as `Orchestrator → ProfileManager → ModelServer`, and the orchestrator already has the `Profiles` port (ADR-0016).

## Decision

1. **`ProfileManager` in `jarvis-core`** implements the orchestrator's `Profiles` port and drives the server through `ModelServer`. The orchestrator reads the active profile at each turn: there is one source of truth.
2. **`ProfileStore` port in `jarvis-protocol`** (`load`, `save_active`, `SavedProfiles`, `StoreError`), implemented by `jarvis-storage`'s `ConfigProfiles` over `config.toml`. As for `ChatModel` (ADR-0015), an adapter depends on the protocol only, never on the core. `ConfigProfiles` records one choice at a time: Windows refuses two renames over the same file at once (`AGENTS.md`), and two read-change-write cycles at once would lose one.
3. **A switch runs in the background**: `select` returns once accepted, `profile.changed` or a notice follows. The active profile changes only once the new model is ready, so turns never run on a model that is still loading. **One switch at a time**: another `profile.select` meanwhile is refused (`invalid_argument`). **Choosing the active profile does nothing** (`custom` with another file brought since is not the active one: it is switched to, JAR-668). A guard task waits for the switch: it always frees the next one, and a panic still gets a notice.
4. **Failure**: the previous profile is started again and a notice says so; if it fails too, the notice says that neither model started (`model.health` shows `down`). If the new model runs but `activeProfile` cannot be recorded, the switch stands and a warning notice says the choice was not saved.
5. **Notices** are Jarvis's own (`pluginId` empty), in the answers' language, and `spoken`: a switch may be asked by voice with the HUD hidden.
6. **At start**, an `activeProfile` that is no longer in `config.toml` is an error, not a silent fallback to the first profile (`AGENTS.md`: a stored value Jarvis cannot read is an error). No profile at all is an error too.
7. **The orchestrator checks the name before ending the turn** (`profile.select`): a mistyped name never cuts the answer in progress (found in review).
8. **Simplification found while doing it**: plain data shared between tasks sits behind `parking_lot`'s `Mutex` and `RwLock` instead of the standard ones. They are blocking locks too, as tokio's docs advise for data, but they have no poisoning (« No poisoning, the lock is released normally on panic », `parking_lot` 0.12.5 source): the 13 `lock().unwrap_or_else(PoisonError::into_inner)` and their helper functions are gone. Version 0.12, the one Tauri already brings, so no new duplicate.
9. **No error turned into a default or ignored** (review of every `unwrap_or*`, `.ok()` and `let _ =`):
   - a skill file that cannot be read, or has no text, refuses its plugin (`EngineError::Skills`, naming the skill), as an unreadable skills folder already did; before, it was skipped with a warning, or listed with an empty summary;
   - when a turn's stream is dropped, the loop stops as on a cancel instead of asking the model and running tools for nobody;
   - a session's turn count is read as a `u32` by rusqlite, which refuses a value out of range instead of saturating it;
   - the core's millisecond conversions live in `jarvis-core/src/clock.rs`: saturating arithmetic, one saturating conversion to the `u32` of `LatencyStats`;
   - the system prompt and the API key are built without ignoring a `fmt::Result` (`String::extend`, `getrandom::u64`).
   Kept on purpose: absent optional fields of the OpenAI stream, a missing `config.toml` (default configuration), the preview of a session with no turn, the « no upper bound » of the history query, and the origin of the first word of a typed request. The test doubles' `emit` and `notify` return whether the core still listens instead of ignoring the send.

## Consequences

- The application loads `ProfileManager` with `ConfigProfiles`, starts it, and gives it to the `Orchestrator` as its `Profiles`.
- `profile.changed`, the switch notices and `model.health` are on the event bus; the HUD's model screen (JAR-20) reads them.
- Notices are only published here; saying a spoken notice aloud as a turn of its own is the notices work (`docs/architecture.md`, Notices).

## Sources

- Project specification, EF-12, §6.3.
- JAR-5 design (Linear), section 6; JAR-43.
- [ADR-0013](ADR-0013-model-server-supervision.md), [ADR-0015](ADR-0015-agent-loop-ports-and-guards.md), [ADR-0016](ADR-0016-orchestrator-and-event-bus.md).
