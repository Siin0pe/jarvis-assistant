# ADR-0124: The microphone is cut for as long as Jarvis runs, and push to talk is a setting

- Status: Proposed
- Date: 2026-12-23
- Ticket: JAR-510, JAR-572

## Context

The voice chain runs in three modes, `listen`, `muted` and `ptt` ([ADR-0038](ADR-0038-voice-service-client.md)), but the core handled no command that changes it and always reported `listen`: only a held Space changed the mode, for the time it was held. JAR-510 asks for a button that cuts the microphone, the name included, a second click that gives back the mode before, and push to talk as a mode of its own.

## Decision

- **Two facts, one mode.** The user cut the microphone, or not; and `pushToTalk` in the settings, off by default. The mode is `muted`, else `ptt`, else `listen`. Opening the microphone again therefore finds the mode it had, and the button and the settings screen cannot disagree. The command says one fact only, `voice.mute { muted }`: a client never chooses the mode it opens in, and only `settings.update` changes `pushToTalk`. It replaces `voice.set_mode`, which carried a mode.
- **The cut is not recorded.** A start opens the microphone: a Jarvis that stays deaf after a restart looks broken. Push to talk is recorded, and told to the voice before it opens the microphone.
- **The voice first.** The core publishes `voice.mode` once the voice took the mode; one it refuses changes nothing, the setting neither. The key held in `listen` publishes nothing: it is not a change of mode.
- **Out of `listen`, Jarvis never shows that he listens when he hears nothing.** The listening goes back to rest, the conversation kept, and an answer opens no follow-up window. `listen.wake` (the shortcut, the tray, the orb's menu) is refused with `microphone_closed`, and so is a press of the key while the microphone is cut. A refusal to the shortcut or the tray, which show none, is a notice that says why. A running turn goes on, and typing works.
- **A key held listens until it is let go.** Its window has no end while it is held: neither an answer that ends, nor a barge-in, nor silence closes it. Released, the voice sends the transcript of what was said, then `voice.released`, and in push to talk the core closes the window on that event. No delay is guessed: only the voice knows whether speech began just before the release. Each press has a number, which `voice.released` names, so the release of an older one never closes a newer one's window. A key pressed before the voice started is kept for it. A voice that never answers leaves the window its usual end (`idleTimeoutMs`).
- **Push to talk is Space held in the window, or a button held on the screen.** No global shortcut: Space alone cannot be taken from every application.
- **A permanent « Parler » button sits beside the microphone cut button** (replaced by « Maintenir pour parler » in push to talk). It sends `listen.wake`, shows « Je t'écoute » while listening, stays active as « Parler » while Jarvis speaks, and is disabled through `aria-disabled` with its reason whenever nobody would hear (« Micro coupé », « Aucun micro », « Voix indisponible », « La voix démarre »).
- **`listen.wake` silences Jarvis when he speaks.** While Jarvis speaks, `listen.wake` silences the voice first (before any listening transition wait, [ADR-0127](ADR-0127-stop-silences-then-pauses.md)) and interrupts the running turn, unless a validation card waits, where only the voice stops so the user can answer the card. The speech is marked cut under the synchronous timers lock so its late `tts.ended` does not reopen an answer follow-up window over the wake window. The cut runs before taking the microphone lock (avoiding a deadlock with a turn changing `pushToTalk`), and the mode is checked before cutting and re-read under that lock before opening listening; a closed microphone (`muted` or `ptt`) refuses without cutting anything.
- **The sounds are the HUD's**, two tones made by Web Audio after the core accepted: no file, no change of the CSP.

## Consequences

- `PROTOCOL_VERSION` is 64: the event `voice.mode`, the command `voice.mute` in place of `voice.set_mode`, the refusal `microphone_closed`, the setting `pushToTalk`. The model changes `pushToTalk` as it does `wakeWord`, with the notice that undoes it; it can never open a microphone the user cut.
- In push to talk a reply to an answer needs the key again.
- The first-launch journey opened again in push to talk, or while the microphone is cut, does not hear « Jarvis » in its microphone step, which then offers « Passer ».
- The echo canceller does not know the HUD's tones: the one that says the microphone opens may enter it. It is no speech, and is not measured.

## Not decided here

- A silence while the key is held: the recognizer still ends the utterance there, as without the key, so a long pause splits a request in two.
- Push to talk while another application has the focus.
- Cutting the microphone from the orb, the tray or a word.
