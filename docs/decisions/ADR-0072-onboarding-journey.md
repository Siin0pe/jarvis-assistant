# ADR-0072: The first-launch journey: seven steps, one `config.toml` key, four commands, the core decides

- Status: Accepted (accepted by the human, 2026-12-09)
- Date: 2026-12-09
- Tickets: JAR-260 (this ADR), JAR-255 (the journey); builds on JAR-261 to JAR-270

## Context

On 2026-12-09 the human decided that a first launch configures Jarvis through a guided journey instead of choosing everything in silence: the graphics card, the language model, the language and the voice, the microphone and the wake word, the downloads. The mockups are validated as a whole (a Claude Artifact, never in the repository). This ADR fixes what the code of JAR-261 (core and protocol) and JAR-263 to JAR-269 (HUD) must build. It adds no code.

What exists, and is reused:

- `config.toml` is edited one key at a time with `toml_edit`, after checking that the whole file still parses ([ADR-0026](ADR-0026-voice-output-kept-in-config.md), the rule in `AGENTS.md`). `autostartAsked` is the precedent for a top-level key that says what the user already answered.
- `profile.select` chooses the model profile, `settings.update` records the language, the voice of each language and the microphone (`CoreSettings.language`, `voices`, `inputDevice`), `voice.test` says a sentence, `voice.list` and `audio.devices` list what to choose from, `models.download` and `models.pause` drive the installer and `models.state` reports it ([ADR-0047](ADR-0047-models-installed-by-the-application.md)).
- The first launch screen of JAR-158 (`Onboarding.svelte`) opens when the HUD sees a model that is not ready in `models.state`. That is a decision taken by the HUD, which [ADR-0005](ADR-0005-hud-svelte-vite.md) forbids (the HUD holds no business logic).
- The catalogue of one language model per card size, installed for the selected profile only, is JAR-253 ([ADR-0071](ADR-0071-language-model-installed-at-first-start.md)); the card and the tier it proposes are JAR-262.

## Decision

### 1. Seven steps, in this order

| Step | Id (protocol) | What it settles |
|---|---|---|
| 1. Welcome | `welcome` | what Jarvis does, what stays on the computer |
| 2. The machine | `machine` | the card and its memory, or none; the driver (JAR-262) |
| 3. The model | `model` | the language model, by profile (`profile.select`) |
| 4. Language and voice | `voice` | the language, the voice of that language, a test listen |
| 5. Microphone and wake word | `microphone` | the microphone, its level, one « Jarvis » said |
| 6. Download | `download` | the progress of `models.state`, pause and resume |
| 7. Ready | `ready` | the user's real shortcuts, an example sentence, the end |

The order is the core's: `OnboardingStep` is a closed enum of `jarvis-protocol` (ts-rs generated), and the HUD draws the rail from the list the core sends, never from a list of its own.

### 2. Going back is always allowed, going forward is one step at a time

- **Back**: to any earlier step, at any time. Nothing a step recorded is undone by going back: the choices live in their own keys (point 4) and the step shows them preselected.
- **Forward**: only to the next step, and only when the core accepts the step being left (rules below). No jump over steps: the core refuses `ready` from `model`, whatever the HUD sends.
- **Which steps may be passed** (the human's rule: the wake word must work for everyone, so it is not passed in silence):
  - Not passed, nothing to pass either: *Welcome*, *The machine* (it informs; no result blocks it: with no NVIDIA card, a driver older than 580 or too little video memory, the step says what to do and the journey goes on, with the smallest profile or the CPU build the release also ships ([ADR-0070](ADR-0070-llama-server-cuda-sidecar.md))), *Ready*.
  - Accepts what is preselected: *The model* (the tier of the card, JAR-262) and *Language and voice* (the system's language, its first voice in `models.lock`). Leaving *The model* requires `activeProfile` to be written in `config.toml`: the HUD sends `profile.select` for the preselected profile when the user changed nothing, so a default is never taken for a choice.
  - May be passed: *Microphone and wake word*, by « Passer ». The microphone stays the system default and the wake word stays on its default sensitivity; *Ready* says that the wake word was not tested and that the shortcut and typing still work.
  - Not passed: *Download*. It ends when `models.state` is `ready`. The user may close Jarvis during it (point 5); it does not need to be left.

### 3. What the HUD does not do: the core decides

| The core decides | The HUD shows |
|---|---|
| whether the journey is open, which step is current, which moves are allowed | the rail, the step's content, Previous and Next, disabled when the core would refuse |
| what the card is, its memory, the driver, the tier proposed | what the core found, in the HUD's text module, in the second person |
| whether a choice is valid, and the write of the key | the controls, and the refusal the core answers with |
| when a model download starts (point 5) | the progress `models.state` carries, in step 6 and as the frame's discreet line during steps 4 and 5 |

The HUD keeps only what is view: the focus on the title of each new step (announced to screen readers), which list is open, the selection not yet sent. It never moves to another step by itself: it sends `onboarding.go` and draws the `onboarding.state` that follows. The JAR-158 rule « open when `models.state` lists a model not ready » goes: the journey opens when the state says `open`, and only then.

### 4. Where the state is kept: one key, `onboarding`

`config.toml` gets one top-level key, `onboarding`, beside `autostartAsked`:

```toml
onboarding = "microphone"   # the step the user is on; "done" once finished
```

- Its value is a step id, or `"done"`. **A missing key means the journey was never started**: the first launch writes nothing; the key appears when the user leaves the first step.
- It holds **nothing else**. The choices stay in the keys that already hold them and are read there: `activeProfile` (the model), `settings.language`, `settings.voices`, `settings.inputDevice`. A second copy in `onboarding` would be a second truth.
- It is written by `ConfigStore` with `toml_edit`, the one key only, after the whole file was checked, through a temporary file, `sync_all`, then `persist` (JAR-261).
- **A value that cannot be read is an error, never a default**: an `onboarding` that is not a step id nor `"done"` stops the start and names the key, like any `config.toml` Jarvis cannot start from (ADR-0026 point 4). The core does not guess that the user finished.
- **The relaunch is not written** (point 6).

### 5. What happens when Jarvis is closed in the middle, and at the next launch

- Each `onboarding.go` is written before it is answered: what the file says is the last step the user reached, to the closing of the window or a crash included.
- **Window closed, Jarvis still running** (the tray keeps it): nothing changes, the downloads go on, the journey is open at the same step when the window comes back.
- **Jarvis quit**: the next launch reads the key, publishes `onboarding.state` with that step and `open: true`, and the HUD opens on it. The choices made are preselected from their own keys. A step that was reached and not left is simply shown again.
- **Downloads.** The listening models and the voices are small and steps 4 and 5 need them (a test listen, a « Jarvis » to hear): the installer starts them at the launch. The language model and its vision projector are tens of gigabytes: **they start in the background as soon as *The model* is left**, never before, so the user chooses first. The download stays visible during steps 4 and 5 as **a discreet line of progress carried by the frame** (the rail or the footer, not by the steps), read from `models.state`; it is not a screen of its own and takes no focus. Step 6 then shows what is left to download. Quitting stops the download and the next launch resumes it from the bytes kept ([ADR-0047](ADR-0047-models-installed-by-the-application.md)). This changes what [ADR-0071](ADR-0071-language-model-installed-at-first-start.md) does at a first start (it downloads the active profile at once, `8gb` by default): JAR-261 makes the installer wait for the model step while `onboarding` is not `"done"`.
- **After `"done"`** the journey never opens by itself, whatever `models.state` says. A model that goes missing later (a digest changed, a file deleted) shows as the installer already shows it outside the journey; how is JAR-263's to settle with the screen of JAR-158, which becomes the content of step 6.
- A profile changed again from step 3 once the download runs follows the active profile: the installer takes the new profile's models, as JAR-253's `SelectedModels` already follows the profile it is given.

### 6. The commands and the event

Four commands, one event. They are parsed with `deny_unknown_fields`, validate first and act second, and a refused one changes nothing. Each new serialized type bumps `PROTOCOL_VERSION`.

| Command | Does |
|---|---|
| `onboarding.get` | answers `OnboardingState` (also in `status`) |
| `onboarding.go { step }` | moves to `step`: back to any earlier step, or forward to the next one when the step being left is accepted; records the step (point 4); refused with a typed error naming the step and the reason otherwise |
| `onboarding.finish` | ends the journey: only from `ready` on a first run (the models of `models.state` ready), from any step when it was relaunched; writes `"done"` on a first run |
| `onboarding.restart` | the settings' « Relancer l'accueil »: opens the journey at `welcome` without writing anything; accepted and ignored while it is open |

```text
onboarding.state { step: OnboardingStep, open: bool, relaunched: bool }
```

Published at each change and at the HUD's connection, kept for `status`. `open` is what the HUD obeys.

**The choices reuse what exists; no second command writes the same key.** The model is `profile.select`. The language, the voice and the microphone are `settings.update` (its revision check and its one-key writes already are the rule), the test listen is `voice.test`, the lists are `voice.list` and `audio.devices`, the downloads are `models.download` and `models.pause`. « Enregistrer un choix » is therefore not a fifth command: it would write `settings.language` by a second road beside the settings page. A choice made in the journey shows at once in the settings, and conversely, because it is the same key.

**Relaunch.** `onboarding.restart` is held in memory (`relaunched: true`); the file still says `"done"`. Closing Jarvis in the middle of a relaunch forgets it: Jarvis is already configured, and the next launch must not take the user through it again. The models already installed are kept, the current choices are preselected, and `onboarding.finish` ends it from any step.

### 7. What this ADR does not decide

The model choice's own screen and the user's own GGUF (JAR-265), the texts, the visuals and the captures (the project's rules: no decorative effects, one plane, the HUD's tokens and themes, contrast of 4.5:1, keyboard and `prefers-reduced-motion`), the detection of the card and the tier rule (JAR-262), and the exact error variants beyond « refused, with the step and the reason ».

## Consequences

- The HUD's first-launch screen stops deciding by itself: JAR-263 mounts the frame on `onboarding.state`; JAR-264 to JAR-269 fill the steps; JAR-158's progress becomes step 6.
- One key, one writer, no copy of the choices: an old `config.toml` stays readable and a later version's defaults still reach it.
- The language model's download moves to the end of step 3 on a first run. A user who never leaves step 3 downloads nothing big, which is the point.
- The wake word may be passed, so a Jarvis can finish the journey without ever having heard « Jarvis » work. *Ready* says so rather than hide it; JAR-270 tests it on a clean machine.

## Decided by the human, 2026-12-09

1. **No migration case.** Nobody has Jarvis yet, so there is no install to carry over: a missing `onboarding` key means the journey was never started, and nothing infers « done » from other keys.
2. **The microphone and wake word step may be passed** (point 2), by « Passer ».
3. **The language model's download starts in the background right after step 3**, stays visible during steps 4 and 5 as a discreet line of progress carried by the frame and read from `models.state`, and step 6 shows what is left (point 5).

## Sources

- JAR-260, JAR-255 and the sub-tickets JAR-261 to JAR-270; the project « 08 · Onboarding » and its rules (2026-12-09).
- [ADR-0005](ADR-0005-hud-svelte-vite.md) (the HUD holds no business logic), [ADR-0026](ADR-0026-voice-output-kept-in-config.md) (one key at a time with `toml_edit`), [ADR-0047](ADR-0047-models-installed-by-the-application.md) (`models.state`, resumable downloads), [ADR-0070](ADR-0070-llama-server-cuda-sidecar.md) (the CUDA build, driver 580 or later).
- `AGENTS.md`, « Record one key of a file the user edits ».
