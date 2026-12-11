# Training data for the « Jarvis » wake word (JAR-89)

Prepared on 2026-12-06 for the openWakeWord model of JAR-90, trained on CPU on the reference machine (i5-3470, no GPU): the human chose openWakeWord for the MVP on 2026-12-06. The script is [`scripts/wakeword/`](../../scripts/wakeword/); no audio is committed. Every source below was checked at its source on 2026-12-06. A non-commercial license is refused, and so is a file with no stated license.

## Running it

```sh
uv venv ~/.local/share/jarvis-bench/wakeword/venv
VIRTUAL_ENV=~/.local/share/jarvis-bench/wakeword/venv uv pip install -r scripts/wakeword/requirements.txt
PY=~/.local/share/jarvis-bench/wakeword/venv/bin/python
$PY scripts/wakeword/wakeword.py download                    # negatives, checked by SHA-256
$PY scripts/wakeword/wakeword.py generate --positives 2000 --negatives 2000
$PY scripts/wakeword/wakeword.py features --limit 200         # a trial, with the CPU time per clip
$PY scripts/wakeword/wakeword.py status                      # sizes against the budget, counts
(cd scripts/wakeword && $PY -m unittest)                     # tests, no model nor network
```

- **Where**: `JARVIS_WAKEWORD_DATA` (default `~/.local/share/jarvis-bench/wakeword/`), 2 GB at most, the venv included. Every write checks the budget, and every download checks that the disk keeps 3 GB free; it stops otherwise.
- **Voices**: the models installed from `models.lock` (`JARVIS_BENCH_MODELS`, default `~/.local/share/jarvis-bench/models/`), plus `vits-ljs` of the TTS bench (JAR-86) and its reference recordings (`JARVIS_BENCH_VOICES`). A missing voice stops the run; `--engines` leaves an engine out.
- **Interrupted runs**: each synthesis's rows go to `clips/pending.jsonl` as it ends; the next run merges them, and never renders again a clip that is kept or dropped.
- **Growing the set**: each clip is drawn from a generator seeded by its own index, so `--positives 6000` after `--positives 2000` keeps the first 2,000 and renders only the new ones. `download --sources fleurs-en-dev fleurs-fr-test` adds the larger subsets.
- **Reproducible**: same seed, same plan. The engines draw their own noise (Pocket TTS, Supertonic), so the audio of a clip can change by a few samples from one run to the next; `clips/manifest.json` holds the SHA-256 of every clip of a run.

## What it produces

```
<data>/background/<source>/*.wav     negatives cut in 30 s pieces, 16 kHz mono, done.json per source
<data>/references/*.wav              Pocket TTS reference recordings, 16 kHz
<data>/clips/{positive,negative}/{train,test}/*.wav
<data>/clips/metadata.jsonl          one line per clip: text, voice, engine, speed, pitch, split, seconds
<data>/clips/dropped.jsonl           syntheses that failed or came out under 0.25 s or over 3 s
<data>/clips/manifest.json           counts, voices and their licenses, SHA-256 over the clips
<data>/features/*.npy, timing.json   openWakeWord features, CPU time per clip
```

| Class | Texts | Notes |
|---|---|---|
| Positive, English | « Jarvis. », « Jarvis? », « Jarvis! », « Hey Jarvis. », « Hey, Jarvis! », « Okay Jarvis. », « OK, Jarvis? » | Every positive ends with the wake word, as openWakeWord places it at the end of its window |
| Positive, French | « Jarvisse. », « Jarvisse ? », « Jarvisse ! », « Dis Jarvisse. », « Dis, Jarvisse ? », « Hé Jarvisse ! », « OK Jarvisse. », « Hey Jarvisse ? » | Written « Jarvis », the French voices say « J'arrive » or « Jarvi » (Parakeet transcripts of the first test); « Jarvisse » is heard « Jarvis » |
| Negative, close words | English: Travis, Harvest, Davis, Mavis, Elvis, Marvin, Harvey, Garvey, Jarrett, service, nervous, jars, Java, Jasper, jealous, carvings, starving, Charvis, « Jar Visa », Jarvik, and « Hey Travis » style phrases. French: Gervais, service, jardin, « J'arrive », Jarnac, Javel, Jasmine, Clovis, Narcisse, Elvis, Garance, Jacques, jarret, larvaire, gravis, avis, « J'avais dit », « Jars vides », Charvisse, Arvisse, and « Dis Gervais » style phrases | openWakeWord's `custom_negative_phrases`; its own adversarial generator reads English only |
| Negative, background | Speech, TV, music, keyboard noise (sources below) | Mixed under the clips, and read as negative windows themselves |

Each synthesis draws a voice (each engine gets a fixed share: Pocket TTS 4, Supertonic 3, Coqui 2, VITS LJSpeech 1), a language the voice speaks, a text, a speed given to the engine (0.8 to 1.25) and gives two clips at two pitches (factors 0.88 to 1.12, a resampling that also changes the length: pseudo-speakers). Pocket TTS says a lone « Jarvis » in 0.4 s, heard « Narvis », so it only gets texts of two words or more. Clips are trimmed to 50 ms around the speech and set to a peak between -12 and -1 dBFS.

**Splits.** `test` holds voices never heard in `train`: Supertonic's M5 and F5, the `marius` reference and one LibriSpeech reference speaker in three for Pocket TTS (FLEURS names no speaker, so none of its references is held out: two files may be one person), and one clip in ten of the single-speaker voices (Coqui, VITS LJSpeech), which are heard in both. About one background speaker or recording in ten (by a hash of the LibriSpeech speaker, the FLEURS utterance or the whole recording) is kept for validation, so no recording straddles training and validation.

## Augmentation and features

`features` follows openWakeWord's `augment_clips` (`openwakeword/data.py`, main branch read 2026-12-06): each clip is placed in a 2 s window (`total_length`: the median clip plus 750 ms, 2 s at least) ending 0 to 200 ms before its end, then tanh distortion (p = 0.25), reverberation (0.5), colored noise at 10 to 30 dB SNR (0.25), background audio at -10 to 15 dB SNR (0.75) and a gain of -18 to 0 dB. Its parametric equalizer and band-stop filter are left out, and its pitch shift is done at generation. The room responses are synthetic (an exponential tail of RT60 0.15 to 0.8 s with early reflections, ported from Kobi's `train_oww.py`), because the MIT survey openWakeWord uses states no license.

Then openWakeWord's chain: `melspectrogram.onnx` (x/10 + 2) and `embedding_model.onnx`, Jarvis's own build of v0.5.1's (`feature-models`, `jarvis-wakeword-features` in `models.lock`, [ADR-0037](../decisions/ADR-0037-wake-word-feature-models-rebuilt.md); v0.5.1's files were used before JAR-90, with the same outputs within 2e-4), give 16 vectors of 96 values per 2 s window. The files are in the shapes openWakeWord's `train.py` reads: `positive_train.npy` (clips, 16, 96), `negative_train.npy` for the close words, `background_train.npy` (windows every 0.5 s, float16) in place of ACAV100M, and `background_validation.npy` (vectors, 96), a stream for false wakes per hour.

## Sources

### Negatives downloaded

| Id | What | Kept | License | Checked at |
|---|---|---|---|---|
| `mini-librispeech-dev-clean-2` | English read speech, 126 MB archive | 2.0 h, 1,090 utterances | CC BY 4.0 | [OpenSLR 31](https://www.openslr.org/31/) |
| `fleurs-fr-dev` | French read speech, 143 MB archive | 0.8 h, 289 utterances | CC BY 4.0 | [google/fleurs](https://huggingface.co/datasets/google/fleurs) (dataset card and tag), revision `70bb2e8` |
| `fleurs-en-dev` (when named) | English read speech, 171 MB archive | up to 2 h | CC BY 4.0 | same |
| `fleurs-fr-test` (when named) | French read speech, 349 MB archive | up to 2 h | CC BY 4.0 | same |
| `commons-newsreel` | Newsreel narration and music (TV) | 15 min | No restrictions (US government work) | [Commons](https://commons.wikimedia.org/wiki/File:POTATO_BUG,_MUTUAL_NEWSREEL_-_DPLA_-_5ff07029352df5c1f4246042016a3e86.mp3) |
| `commons-computer-keyboard`, `commons-laptop-keyboard` | Typing, as Wikimedia's MP3 transcodes (the Ogg files carry an Ogg Skeleton stream libsndfile cannot open) | 2.5 min | Public domain | Commons: [1](https://commons.wikimedia.org/wiki/File:Computer_keyboard.ogg), [2](https://commons.wikimedia.org/wiki/File:Laptop_keyboard.ogg) |
| `commons-anthem-vocal` | Sung music | 3 min | Public domain | [Commons](https://commons.wikimedia.org/wiki/File:Amar_Sonar_Bangla_-_official_vocal_music_of_the_National_anthem_of_Bangladesh.ogg) |
| `commons-mendelssohn-*` | Orchestra, orchestra with choir (European Archive) | 14 min | Public domain | Commons, `A Midsummer Night's Dream Op. 61` Scherzo, Song with choir, Wedding March |

Each download is checked by size and SHA-256 (in `sources.py`); the Commons SHA-1 matched the one the Commons API gives. Utterances whose transcript holds a word starting with « jarv » are left out (none in these subsets). In all, 3.4 h of negatives by default, against the 10 h JAR-91 asks for validation: `fleurs-en-dev` and `fleurs-fr-test` add up to 4 h within the budget.

### Voices

| Engine | Voices | License | Checked at |
|---|---|---|---|
| Coqui VITS CSS10 (French) | 1 reader | Weights BSD-3-Clause, corpus Apache-2.0 | [ADR-0032](../decisions/ADR-0032-speech-synthesis-voices.md), [model card](https://huggingface.co/neongeckocom/tts-vits-css10-fr) |
| Supertonic 3 (French and English) | 10 built-in (M1-M5, F1-F5) | Weights OpenRAIL-M (use restrictions, commercial use allowed), code MIT | the model's README and LICENSE, [Supertone/supertonic-3](https://huggingface.co/Supertone/supertonic-3) |
| Pocket TTS (English) | Cloned from references: `alba` (CC BY 4.0), `marius` (CC0), `estelle` (CC0, French speaker), and 24 speakers of Mini LibriSpeech and FLEURS fr (CC BY 4.0), the French ones giving an English « Jarvis » with a French accent | Weights CC BY 4.0 | the model's README; [kyutai/tts-voices](https://huggingface.co/kyutai/tts-voices) for the references |
| VITS LJSpeech (English) | 1 reader | LJSpeech is public domain; **the weights' source repository states no license** (ADR-0032); the sherpa-onnx card says Apache-2.0 | ⚠️ the human decides before a model trained on it ships; `--engines` leaves it out |
| espeak-ng (optional, `--engines espeak`) | 30 voices and variants | GPL-3.0: run as an external program when installed, never a dependency | not used by default |

### Refused

| Source | Why |
|---|---|
| openWakeWord's precomputed features (ACAV100M, 2,000 h; validation set, 11 h) | CC BY-NC-SA 4.0 ([davidscripka/openwakeword_features](https://huggingface.co/datasets/davidscripka/openwakeword_features)). JAR-91 planned to read its validation set: refused, `background_validation.npy` stands in |
| MIT environmental impulse responses | No license stated, neither on the [survey page](https://mcdermottlab.mit.edu/Reverb/IR_Survey.html) nor on the [Hugging Face copy](https://huggingface.co/datasets/davidscripka/MIT_environmental_impulse_responses) |
| Pocket TTS reference `fr-cml-10087` | CML-TTS is CC BY 4.0, but the license of its ai-coustics enhancement is not stated |
| Kyutai's `expresso` and `ears` references, Meta's MMS voices | CC BY-NC (ADR-0032) |
| DEMAND noise (CC BY-SA 3.0) | Allowed, but Zenodo refused this machine (HTTP 403); left for later |

## The human's recordings and the tower (JAR-90)

The final training runs on the human's tower, which has an NVIDIA GPU (decided 2026-12-06); this machine only runs small trials. One command does it all (`scripts/wakeword/LISEZMOI.md`, in French for the human):

```sh
python scripts/wakeword/wakeword.py build --synthetic synthetic.zip --recordings out.zip --out run1
```

- **Inputs.**
  - `--synthetic`: the zip(s) of JAR-124. They unzip into a data folder with this page's layout (`features/*.npy`, `clips/metadata.jsonl`, `background/`).
  - `--recordings`: one zip per person, in either of two layouts. Both carry a `labels.jsonl`, where a redone take repeats its audio path and the last row wins.
    - **The web page** `jarvis-kit.html` (`jarvis-enregistrements-<name>-<date>.zip`):
      - `<name>/serie/blocNN/bloc.wav`, with the cues in `cues_s`;
      - `<name>/pieges/piege-NNN.wav`: a `piege` whose text names « Jarvis » is a `mention`, any other is a `near`;
      - `ambiance/ambiance-NN.wav`.

      Its per-cue clips (`serie-clip`) are not used, because the cues are cut again from `bloc.wav`. Its `mesure` takes are for the transcription's WER (JAR-117), not for the wake word.
    - **`record.py`'s `out.zip`**: `<name>/serie/blocNN__*.wav`, then `wake`, `call`, `near`, `mention` and `ambient/`.

    Each zip unzips into its own folder. With several zips, ids and split groups carry the zip's rank, so two people who both left the default name « moi » do not collide.
- **The real takes** (`personal.py`):
  - **Cut and keep the series.** Silero VAD v6 finds the speech in each series block. The cues are known, so the VAD alone decides (`serie_take`): a take is kept when exactly one speech segment starts between 0.1 s before its cue and 1.2 s after, lasts 0.3 to 1.2 s, has no other speech within 0.25 s, and peaks between 1 % (-40 dBFS) and 99 % of full scale. Its end is the end of « Jarvis », and a positive training clip ends 0.2 s after it. Parakeet's transcript stays in the row as a hint (`heard`, `parakeet_jarvis`).
    - Why: the first tower run filtered the series on Parakeet's transcript, and dropped 73 takes of 84. A lone « Jarvis », said by the human, is heard « Ciao », « Charlie », « J'arrive », « Paris »… On the same recordings (`rec-moi-1949`), the VAD rule keeps 74 of 84: 9 cues with no speech (the whispered block) and one 1.2 s utterance are dropped. The bounds come from those takes: they start 0.0 to 1.1 s after the cue and last 0.31 s (whispered) to 1.17 s (drawn out).
  - **Check the prompts.** Parakeet transcribes the other takes. A `wake` or `call` take is kept if the transcript has « Jarvis » or a spelling Parakeet gives a half-heard one (Javis, Charvis, Tavis; not Gervais or J'arrive). A `near` or `mention` take is kept if its transcript matches the prompt (difflib ratio 0.5 or more). A `mention` also needs « Jarvis » heard, to place it, and Parakeet's timestamps give its end.
  - **Split.** One kept take in two trains and the next is held out, in each series block and in each prompt section and condition. The ambient hour only judges, as the kit's README promises the human.
- **Training.**
  - The real training takes go through the synthetic clips' augmentations, 10 windows each (`--rounds`).
  - Every batch draws 10 real positives and 10 real negatives on top of openWakeWord's 50 + 50 + 1,024. About 40 real takes against 1,634 synthetic clips: each real take is drawn about eight times as often.
  - `near` and `mention` are hard negatives, as 2 s crops every second. A crop ending in the 0.5 s after a mentioned « Jarvis » is left out: it sounds exactly like a call, and would teach the model to miss calls.
- **Verifier.** openWakeWord's custom verifier: a logistic regression on standardized 16 × 96 windows. It learns the human's training takes against their `near` and `mention` crops and background windows (four per positive). Where the main score reaches 0.1 (openWakeWord's `custom_verifier_threshold`), the verifier's score replaces it. It holds the human's voice: it stays on the tower and is not published. Running it on the user's machine is JAR-125.
- **Judgment.** Each held-out take streams through the features, with 1 s of noise at its own floor before it. A take wakes Jarvis if one window reaches 0.5. `report.json` gives:
  - recall per series condition and prompt section;
  - close words accepted on the held-out `near` and `mention`;
  - false wakes per hour on the ambient hour, with the time of each;
  - each figure with the main model alone and with the verifier.
- **Outputs.** `jarvis.onnx`, `jarvis-verifier.onnx`, `SHA256SUMS` and `report.json`; `run1/data/` keeps the human's takes and never leaves the tower.
- **Device.** `--device auto` trains on CUDA when torch sees a GPU, otherwise on the CPU. The export and the final measures always run on the CPU, where Jarvis runs the model.

### The training loss (found 2026-12-06)

openWakeWord's `train.py` weighs each negative example up to 1,500 against 1 for a positive. On these data, every model trained that way scored every window under 0.5 within a few hundred steps (recall 0). The test held with ReLU and with LeakyReLU, and with maximum weights of 30, 300 and 1,500. With 50 positives among about 1,100 examples, the positives carried almost none of the loss.

`train.py` now weighs each class's mean loss instead, the negatives' by a factor that grows to `--max-negative-weight` (default 100). It never keeps a checkpoint that wakes on nothing. On CPU here, 1,500 steps, with recall on the held-out synthetic positives:

| Negative weight | Recall | False wakes per hour (0.15 h of held-out background) |
|---|---|---|
| 3 | 0.81 | 240 |
| 10 | 0.74 | 117 |
| 30 | 0.63 | 39 |
| 100 | 0.51 | 19 |
| 300, 1,000 | 0 (collapsed) | 0 |

These are short runs: the tower trains 50,000 steps on JAR-124's larger set. The background, 3.4 h of downloaded speech and music, is far smaller than the thousands of hours of ACAV100M openWakeWord trains on, and the false wake rate depends on it. `build` stops with an error if the chosen model wakes on no held-out positive.

A full CPU run of 50,000 steps was stopped after 52 min, before the end of its first sequence. The machine's load average was about 13, and the run had nice 10.

## Real negatives and the threshold (JAR-90, after the first tower run)

The first tower run (2026-12-06, CUDA, 14 min) woke 392 times an hour on 10 min of the human's room, 106 with the verifier; on its synthetic validation, recall 0.64, close words accepted 0.14, about 355 false wakes an hour. It had trained on 9,400 windows of close words and 36,000 of background (3.4 h of speech and music).

**Real negatives** (`negatives.py`, `wakeword.py negatives --out <folder>`, or `build --negatives <folder>`). About 126 h, downloaded once with resume and turned into features in `--jobs` processes, then reused by every build. Licenses checked at each source on 2026-12-06:

| Corpus | Hours | License | Checksum |
|---|---|---|---|
| Multilingual LibriSpeech, French: 2 train shards of 34 ([facebook/multilingual_librispeech](https://huggingface.co/datasets/facebook/multilingual_librispeech), revision `2e83e61`, Ogg Opus in parquet) | about 63 | CC BY 4.0 ([openslr.org/94](https://www.openslr.org/94/), dataset card) | SHA-256 (Hugging Face LFS) |
| LibriSpeech train-clean-100: 5 shards of 14 ([openslr/librispeech_asr](https://huggingface.co/datasets/openslr/librispeech_asr), revision `71cacbf`, FLAC in parquet) | about 36 | CC BY 4.0 ([openslr.org/12](https://www.openslr.org/12/)) | SHA-256 (Hugging Face LFS) |
| MUSAN music and noise ([openslr.org/17](https://www.openslr.org/17/), one 11 GB archive) | about 27 | per file: public domain or CC BY only | MD5, the only one OpenSLR publishes |

- **Left out.**
  - Common Voice (CC0): since October 2025 only [Mozilla Data Collective](https://community.mozilladatacollective.com/faq-can-i-get-the-common-voice-or-other-mdc-datasets-from-other-platforms-like-github-or-hugging-face/) serves it, after an account and accepted terms (« You will only be able to download datasets after accepting terms », its API reference), so no script fetches it unattended. Unofficial copies sidestep its consent removal: not used.
  - MUSAN's paper says it holds only content that allows commercial use, but its per-file `LICENSE` lists name 32 music files CC BY-ND (e.g. jamendo, « Attribution-NoDerivs 3.0 Unported ») and 12 with no license line; both are refused. CC BY-SA (282 music files, 19 h) is refused too, to keep licenses that ask only for attribution. A file no `LICENSE` block names is refused. Kept: music 20.5 h (rfm 8 h, fma 5.7 h, fma-western-art 3.7 h, hd-classical 2 h, jamendo 1.1 h), noise 6.2 h. The `LICENSE` texts were read from a copy (`csukuangfj/musan-subset`); the script reads them from the archive itself.
  - MUSAN's speech (LibriVox and US government, public domain): the read speech above covers it.
- **Utterances saying « Jarvis »**: left out by their transcript (`jarv`).
- **Split by speaker** (MUSAN: by file), by a hash: 5 % `select`, which joins the held-out background to choose the checkpoint, 10 % `test`, about 10 h never used to train nor choose, which measures the false wakes of the threshold table. Training windows are taken every 1.28 s without overlap, as openWakeWord's ACAV100M features (5.6 million windows for 2,000 h).

**Compared with openWakeWord** (`examples/custom_model.yml`, `train.py`, notebook, commit `368c037`):

| | openWakeWord | Jarvis |
|---|---|---|
| Model | DNN, `layer_size` 32 | same |
| Steps | 50,000, then two sequences of 5,000 | same |
| Positives | `n_samples` 10,000 (« minimum of 20,000 recommended, often 100,000+ is best »), 1 augmentation round | 12,000 clips; `build --synthetic-rounds 2` adds two rounds (about 29,000 training windows) |
| Negatives | ACAV100M, about 2,000 h (CC BY-NC-SA, refused); its README's models used about 30,000 h | about 126 h of real speech, music and noise, plus 3.4 h and the close words |
| Batch | 50 positives, 50 close words, 1,024 ACAV100M | same, the background pool holding the real negatives |
| Negative weight | up to 1,500 per example | up to 100 on the class mean (see above) |
| False positives per hour | every 80 ms window ≥ 0.5 counted, on an 11 h validation set (CC BY-NC-SA) | one wake per 1.28 s refractory time, as Jarvis counts them, on the held-out real negatives |
| Threshold | trains and reports at 0.5; « determine the best threshold for your environment » (README); targets under 0.5 false accept per hour and under 5 % false rejects | `report.json` gives recall, close words accepted and false wakes per hour at 10 thresholds (0.3 to 0.999), on the synthetic test positives and the held-out real negatives, then on the human's held-out takes and room with and without the verifier, and the lowest threshold under 1 and 0.2 false wakes per hour |

§6.1's target, fewer than one false wake an hour and under 5 % missed, is read from that table: the threshold under 1 false wake per hour on the held-out real negatives, and its recall on the human's held-out takes. Jarvis's sensitivity (`wakeThreshold`) maps onto the threshold on a logarithmic scale (« The app's default sensitivity », below).

## The published model (essai2, JAR-90)

The tower's second run (2026-12-06, `report.json` of essai2) published `jarvis.onnx` under the release `models-wakeword-v1`. It has 205,385 bytes, SHA-256 `2a75a827…c686`, and is `jarvis-wakeword` in `models.lock`.
- **Model.** Two runs with the same start, averaged by weight interpolation: `0.5 × (personal batch 10, negative weight 100) + 0.5 × (25, 150)`. Each ran 30,000 steps on 110 h of background.
- **Verifier.** The run `bg-r10-w100` trained it on 36 of the human's series takes. It is personal, so it is not published.
- **Tower scripts.** The tower ran with local changes that are not in git yet: the series window (one VAD segment of 0.25 to 1.6 s after the cue), FLEURS French train in the negatives, `JARVIS_WAKEWORD_BUDGET_BYTES` set above the tower's 200 GB default, the sweep and the interpolation. They follow once the human sends them. Until they land, the repository's scripts cannot rebuild this model: today they cut the series with a different window.

**Chosen threshold: 0.995, with the verifier.** Measured on the human's held-out takes and room, and on the held-out real negatives:

| Threshold | Recall, with the verifier | Close words accepted | Room, false wakes/h | Real speech, false wakes/h |
|---|---|---|---|---|
| 0.5 | 0.833 | 0.273 | 112.1 | 5.72 |
| 0.9 | 0.833 | 0.182 | 37.4 | 2.23 |
| 0.98 | 0.806 | 0 | 6.2 | 1.07 |
| 0.99 | 0.806 | 0 | 0 | 0.87 |
| 0.995 | 0.806 | 0 | 0 | 0.39 |

**The model alone, without the verifier.** Measured here on 2026-12-06. The human's recordings (`rec-moi-1949`) were cut with an approximation of the tower's series window: one VAD segment of 0.25 to 1.6 s, starting 0 to 1.6 s after the cue. That keeps 36 held-out series takes, the tower's number. Then `verifier.evaluate` ran with essai2's two models.

The cut is close to the tower's but not the same. With the verifier, it matches the tower at 0.995 (0.806), but it is one take higher at the other thresholds: 0.861 against 0.833 at 0.5 and 0.9, and 0.833 against 0.806 at 0.98 and 0.99. The model-alone recalls are therefore within about one take of 36 (0.03).

| Threshold | Recall, model alone | Recall, with the verifier | Close words accepted, alone | Room false wakes/h, alone (0.16 h) |
|---|---|---|---|---|
| 0.5 | 0.833 | 0.861 | 0.18 | 56.1 |
| 0.9 | 0.639 | 0.861 | 0.09 | 18.7 |
| 0.95 | 0.611 | 0.833 | 0.09 | 12.5 |
| 0.98 | 0.583 | 0.833 | 0.09 | 0 |
| 0.99 | 0.444 | 0.833 | 0.09 | 0 |
| 0.995 | 0.222 | 0.806 | 0.09 | 0 |

The model alone has not been measured on the held-out real speech: those features stay on the tower.

**Known defects.**
- **One voice.** The model is tuned on the human's voice. With the verifier at 0.995, held-out synthetic voices are woken 0.13 of the time and their close words 0.003. The model and its verifier are made for the human; anyone else needs their own takes.
- **The verifier is the user's own.** The app loads it from `<data>/wakeword/jarvis-verifier.onnx` when it is there (JAR-130); JAR-125 trains it on the user's machine. Without it, the model runs alone: recall 0.22 at 0.995.
- **VITS LJSpeech in the training data.** The synthetic set of the tower (`tower-report.json`) holds 1,198 positive and 1,178 negative LJSpeech clips. The source repository of that voice's weights states no license, and the table above says the human decides before a model trained on it ships. The model's `license` field in `models.lock` names it.

**The app's default sensitivity: 50, a score of 0.995 with the verifier and 0.98 without (JAR-130).**
- **The scale.** JAR-94 compared the score in hundredths: setting `s` woke at `1 - s/100`, setting 1 gave 0.99, and no setting gave 0.995. `WakeSensitivity` is now logarithmic in the margin below 1: setting `s` wakes at `1 - margin * 10^((s - 50) / 20)`, where the margin is the stage's: 0.005 when the verifier judges, 0.02 for the model alone. Next to the default a step moves the verified threshold by less than 0.001; 30 gives 0.9995 and 0.998, 70 gives 0.95 and 0.8; 0 still turns waking off, and 100 wakes on any speech.
- **Why one setting, two thresholds.** The verifier sharpens the scores near 1: the same threshold does not mean the same thing with and without it. The user sets how readily Jarvis wakes; the stage in use says which score that asks for.
- **With the verifier, 0.995**: essai2's chosen threshold, recall 0.81, no close word, no room false wake and 0.39 false wakes per hour of held-out real speech (the table above).
- **The model alone, 0.98**: JAR-90's proposal. At the old default, 0.5, the model alone wakes 56 times an hour in the human's room and accepts 0.18 of the close words; at 0.98 it keeps 0.58 recall, accepts 0.09 of the close words and has no false wake on 0.16 h of room. At rest, a wake also needs the transcript to call Jarvis (JAR-95), which drops the close words a transcript tells apart. The model alone has not been measured on real speech at 0.98.
- **Saved settings.** A config saved earlier keeps its `wakeThreshold`, now read on the new scale. Only a value the user changed is saved (ADR-0026), so a config that kept the default takes 50.
- **The 20 steps per decade and both margins are proposed**, in docs/rules/numbers.md's table, to be confirmed by the human.

**The app's chain on the held-out takes (JAR-130).** `jarvis-bench chain takes` streams each held-out take of `takes.jsonl` through Jarvis's `OpenWakeWord`, as `verifier.evaluate` does in Python, with or without `--wake-verifier`. On the takes cut here (above), with essai2's two models, it gives the Python figures exactly:

| Threshold | Recall, alone | Recall, with the verifier | Close words, alone | Close words, with the verifier | Room false wakes/h, alone | Room false wakes/h, with the verifier |
|---|---|---|---|---|---|---|
| 0.5 | 0.833 | 0.861 | 0.182 | 0.273 | 56.1 | 112.1 |
| 0.9 | 0.639 | 0.861 | 0.091 | 0.182 | 18.7 | 37.4 |
| 0.98 | 0.583 | 0.833 | 0.091 | 0 | 0 | 6.2 |
| 0.99 | 0.444 | 0.833 | 0.091 | 0 | 0 | 0 |
| 0.995 | 0.222 | 0.806 | 0.091 | 0 | 0 | 0 |
| Setting 50 (0.98 alone, 0.995 verified) | 0.583 | 0.806 | 0.091 | 0 | 0 | 0 |

36 « Jarvis » takes, 11 close words and mentions, 0.16 h of room; measured 2026-12-07 on the reference machine (a debug build, load average 20: the figures do not depend on time). The verifier at 0.995 gives essai2's tower figure, 0.806; the takes cut here are one take higher than the tower's at the lower thresholds (above). Commands:

```sh
ORT_DYLIB_PATH=<libonnxruntime.so> jarvis-bench chain takes --takes <data>/personal/takes.jsonl \
  --wake-models <models> [--wake-verifier <folder holding jarvis-verifier.onnx>] --out <reports>
```

## The synthetic set on the tower's GPU (JAR-124)

On the reference machine a synthesis takes 2 to 7 s under load: 20,000 clips would take a night. The human's tower runs the same scripts on its NVIDIA GPU, in one command (`scripts/wakeword/LISEZMOI-TOUR.md`, in French for the human):

```sh
bash scripts/wakeword/tower.sh                                        # Linux
powershell -ExecutionPolicy Bypass -File scripts\wakeword\tower.ps1   # Windows
```

- **Environment.** uv 0.13.5 (installed if missing) creates `~/jarvis-wakeword/venv` (`JARVIS_TOWER_ROOT`) with Python 3.11, then installs `requirements-tower-{linux,windows}.txt`, then torch from the CUDA index alone (`requirements-tower-torch.txt`, for JAR-90's training; last, so its exact NVIDIA pins win). The CUDA builds of sherpa-onnx, onnxruntime-gpu and torch are checked by SHA-256; NVIDIA's library packages are pinned by version (PyPI) or by torch. On Windows the synthesis has an environment of its own, `venv-tts` (`requirements-tower-windows-tts.txt`): `nvidia-cudnn-cu12` and `nvidia-cudnn-cu13` both install into `site-packages/nvidia/cudnn/bin` (read in their wheels), so one environment cannot hold sherpa-onnx's CUDA 12 cuDNN and onnxruntime's CUDA 13 one.
- **Wheels**, checked at their source on 2026-12-06:
  - sherpa-onnx's CUDA wheels are listed at [k2-fsa.github.io/sherpa/onnx/cuda.html](https://k2-fsa.github.io/sherpa/onnx/cuda.html) and hosted on Hugging Face (`csukuangfj2/sherpa-onnx-wheels`, commit `c9f5ed2`). Linux: `2.0.3+cuda13.cudnn9.onnxruntime1.28.2`, the pinned version. Windows: no CUDA wheel exists for 2.0.2 or 2.0.3, so `2.0.1+cuda12.cudnn9`; sherpa-onnx's CHANGELOG lists no change to speech synthesis in 2.0.2 and 2.0.3. Both are self-contained (no `sherpa-onnx-core`; read in the wheels' metadata).
  - onnxruntime-gpu 1.32.0, the pinned version, is on [PyPI](https://pypi.org/project/onnxruntime-gpu/1.32.0/) for Linux x86_64 and Windows, built for CUDA 13. Its `cuda` and `cudnn` extras bring CUDA and cuDNN as NVIDIA's pip packages.
  - torch 2.15.0, the CPU wheel's version, has no cu128 build; `cu132` exists for both systems ([download.pytorch.org/whl/torch](https://download.pytorch.org/whl/torch/)).
- **CUDA libraries.** Neither runtime ships CUDA, and nothing searches `site-packages/nvidia/`: `gpu.py` loads NVIDIA's pip libraries by full path before the first session, so each CUDA provider finds them by name. The driver must support CUDA 13 (580 or later).
- **Proof that the GPU is used.** sherpa-onnx never fails when CUDA does not start: it logs « Fallback to cpu » and runs on the CPU (`session.cc`, v2.0.3). `tower.py` synthesizes one sentence per engine in a child process and reads its stderr, then reads the stderr of every synthesis process of the real run (`logs/generate.log`): one process out of four can fail to start CUDA (GPU memory) when the probe passed. onnxruntime also falls back with a warning only, so `OwwFeatures` refuses a session whose first provider is not the one asked. With `--provider auto` (the default), a failing or slower CUDA falls back to the CPU and the report says so; `--provider cuda` stops instead.
- **Same output as on the CPU.** `generate` and `features` take `--provider cuda` and nothing else changes: same voices, held-out voices, filters, seed and `metadata.jsonl`. The default seed and 12,000 clips of each class contain the reference machine's 1,908 and 1,862, plus about 10,000 new ones. Syntheses run in 4 processes of 2 threads (`--jobs`); sherpa-onnx has no batch synthesis. Interrupted runs resume, as on the CPU.
- **Outputs**, under the root: `jarvis-wakeword-synthetic.zip` (the data folder without its downloads, the input of `wakeword.py build --synthetic`), `jarvis-wakeword-features.zip` (features and the clips' metadata only, to send when the audio is too heavy), and `tower-report.json` (system, GPU, provider used, probe times, each step's duration, counts and zip sizes).
- **Models**: `models.lock`'s voices, `jarvis-wakeword-features`, Parakeet and Silero VAD v6 (for `build`; `--install-only` installs the models and stops, for a tower that only trains), plus VITS LJSpeech and the bench's three Pocket TTS references, pinned in `tower.py` with SHA-256 (the references are byte for byte the bench's files, at `kyutai/tts-voices` commit `323332d`).
- **Trial here** (CPU, 20 + 20 clips, `--provider cpu`): see Measures.

## Questions settled in JAR-90

- **openWakeWord's own feature models**: rebuilt from Google's Apache-2.0 `speech_embedding` weights and torchaudio (BSD-2-Clause), decided by the human ([ADR-0037](../decisions/ADR-0037-wake-word-feature-models-rebuilt.md)).
- **ONNX Runtime from Rust**: `ort` `=2.0.0-rc.15`, an exception to ADR-0008 ([ADR-0040](../decisions/ADR-0040-ort-release-candidate-for-the-wake-word.md)).
- **First generation's test split**: the 2,000 + 2,000 clips of 2026-12-06 were rendered before the review moved the held-out Pocket TTS references to LibriSpeech speakers only, so a few FLEURS references are in `test`: two FLEURS files may be one person, and the test recall may be slightly optimistic.

## Measures

i5-3470, 4 cores without AVX2, shared with other workers: the load average was 12 to 14 during these runs (another bench and compilations), so wall times are pessimistic. CPU times are the process's own (`time.process_time`).

### openWakeWord features (trial, 2026-12-06 12:08, under the bench lock)

`features --rounds 10 --threads 1 --limit 60` on 20 clips (200 augmented windows) and 0.49 h of background:

| Step | CPU per 2 s window, 1 thread |
|---|--:|
| Augmentation (placement, distortion, FFT reverberation, noise, background) | 2.6 to 3.3 ms |
| Mel spectrogram + embeddings (onnxruntime 1.32) | 63.6 to 65.4 ms |
| Background audio, as a stream | 171 CPU s per audio hour (19 windows of 2 s per CPU second) |

The reverberation was a direct convolution first: up to 1.1 s for one clip, more than the features; `scipy.signal.oaconvolve` brought it to a few ms (found by `/simplify`).

### Estimate of a full training on CPU (JAR-90)

openWakeWord's example asks for 20,000 positives at least, often 100,000, and as many adversarial negatives (`examples/custom_model.yml`).

| Step | Work | CPU time (estimate) | On 4 cores |
|---|---|--:|--:|
| Features, 20,000 positives + 20,000 close words, 2 augmentation rounds | 80,000 windows × 65 ms | 1.5 h | about 25 min |
| Features, 100,000 + 100,000, 2 rounds | 400,000 windows | 7.2 h | about 2 h |
| Background, 3.4 h (7.4 h with the two larger FLEURS subsets) | 171 s per hour | 10 to 21 min | a few minutes |
| Model training: openWakeWord's DNN (32 units) on 16 × 96 inputs, 50,000 steps | small dense layers | not measured here (no torch in this venv); Kobi's similar MLP took about 15 min on this machine with 3 threads | — |

The synthesis, not the features, sets the length of a run: see the generation measures below.
