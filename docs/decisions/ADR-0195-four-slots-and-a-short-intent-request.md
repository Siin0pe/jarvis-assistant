# ADR-0195: Four slots and a short intent request while Jarvis thinks or speaks

- Status: Proposed; the join of point 3 superseded by [ADR-0224](ADR-0224-a-sentence-is-never-joined-to-the-last.md)
- Date: 2026-12-29
- Ticket: JAR-789
- Supersedes: point 3 (one slot) of [ADR-0088](ADR-0088-language-model-whole-on-the-gpu.md)
- Amends: point 9 of [ADR-0016](ADR-0016-orchestrator-and-event-bus.md) (the stop word list), point 3 of
  [ADR-0083](ADR-0083-rest-and-pause-on-request.md) (the spoken pause phrases), and the
  pause-phrase amendment of [ADR-0101](ADR-0101-model-pauses-and-stops-itself.md) (JAR-485)
- Amends: [ADR-0188](ADR-0188-stop-heard-while-jarvis-thinks.md) (the immediate stop lexicon is « stop » alone)

## Context

[ADR-0088](ADR-0088-language-model-whole-on-the-gpu.md) gave llama-server one slot (`--parallel 1`) because Jarvis runs one turn at a time. Deciding with the model what the user asks while Jarvis thinks or speaks needs a second request while the turn still runs, so the server must serve several requests at once.

The shipped llama-server is b13551. An explicit `--parallel N` leaves `kv_unified` false: `common.h` initialises it false, and `tools/server/server.cpp` sets it true only when `--parallel` is left at auto (`-1`). Without the unified KV cache, `src/llama-context.cpp` sets `n_ctx_seq = n_ctx / n_seq_max`, so `--parallel 4` on a 32k profile would give each slot 8k and the main turn would lose three quarters of its context. The unified cache (`--kv-unified`) keeps one KV buffer shared across the sequences and sets `n_ctx_seq = n_ctx`, so each slot may use the full context.

The old stop and pause phrase lists decide before the model whether a sentence asks to stop, to pause or for nothing. They miss wordings and make the core act on a list the model cannot see.

## Decision

1. **Four slots with a unified KV cache.** llama-server is launched with `--parallel 4 --kv-unified`, keeping the profile's `--ctx-size`. The main turn keeps its full context from the shared pool; the short request occupies a slot only while it runs. This replaces point 3 of ADR-0088.
2. **A short intent request.** A final sentence heard while a turn runs or Jarvis speaks goes to a short request on the same model, in a task of its own, with a JSON-schema `response_format` constrained to `stop`, `pause`, `rien` and `demande`, thinking off and no tools. It never blocks the running turn or the voice's event loop. It has 3 s (ENF-01, not measured on this request). No answer in that time, or a missing or unreadable one, leaves the running turn alone, and a notice on screen, never said aloud, says the sentence did nothing (JAR-891).
3. **What each answer does:** `stop` ends the running turn and silences the voice as a hand cut; `pause` ends the turn and pauses listening; `rien` ignores the sentence and leaves the turn running; `demande` interrupts the turn and runs the sentence as a new request through the usual direct-command path, joining a rest of the request when it goes on with it ([ADR-0133](ADR-0133-unfinished-requests.md)). A `demande` needs no listening window, since the turn or Jarvis's speech can outlast it; the bound of requests without « Jarvis » ([ADR-0097](ADR-0097-follow-up-hears-every-reply.md)) still holds, a turn whose card was answered takes none without a window ([ADR-0157](ADR-0157-card-answered-by-voice.md)), and a refused one is said on screen. A late answer for a sentence older than what was asked since (its end of speech for a spoken request) or than a stop, said or by hand, since it came is ignored (JAR-891).
4. **« stop » alone cuts without the model.** The voice's immediate barge-in and silent-stop partial checks accept only « stop » (with Jarvis's name or repeated); the other stop phrases and the pause phrase list are removed from the protocol and the core. No new word list is added: the model reads each sentence against the four intents. An open validation card still takes its « oui » and « non » without the short request.
5. **Nothing is announced without measure.** The PR gives the measurement command for the measurement machine (memory, delay and errors). Slots add one recurrent state per extra slot on models with linear attention (201 MiB for four slots against 50 MiB for one on Qwen3.5, ADR-0088).

## Consequences

- The main turn keeps the whole `--ctx-size`; concurrent slots share the same pool instead of multiplying the KV cache by four. A long main turn leaves less room for a short request while it runs.
- Speech over Jarvis no longer cuts him at the first word: only « stop » does. Other sentences reach the model through the short request, which adds its decision near the speech end.
- « Tais-toi », « arrête », « pause » and their variants are no longer recognised by word lists; the model maps them to `stop`, `pause`, `rien` or `demande`.
- `SpeechJudge` and `SpokenIntent` are internal protocol traits and types, not serialized; `PROTOCOL_VERSION` does not change.
- Removed: the per-language stop phrase modules of `jarvis-protocol`'s `stop_words` (`STOP_PHRASES`, `OverVoice`, `ARRETE`), the `Pause` phrases of `DirectCommand`, and the immediate barge-in on any non-echo word.

## Sources

- llama.cpp b13551: `common/common.h` (`kv_unified = false`), `common/arg.cpp` (`--parallel`, `--kv-unified`), `tools/server/server.cpp` (`n_parallel` auto sets four slots and `kv_unified = true`), `src/llama-context.cpp` (`n_ctx_seq = n_ctx / n_seq_max` when not unified, `n_ctx_seq = n_ctx` when unified), `tools/server/README.md` (`--parallel`, `--kv-unified`).
- JAR-789 ticket and the list audit « Rustines de Jarvis » (L14 stop lists, L3a pause list).
- [ADR-0088](ADR-0088-language-model-whole-on-the-gpu.md) for the memory of the slots and the projector placement.
