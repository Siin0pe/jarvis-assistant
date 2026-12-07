# The whole voice chain on synthetic speech (JAR-139)

JAR-139, measured on 7 December 2026, the night before the human's own evaluation. Every number here is a **synthetic estimate**: speech made by Kyutai's Pocket TTS, played into a file microphone, on the reference machine under the load of other workers. JAR-117 (end-to-end first word with the human's voice), JAR-118 (barge-in and « stop » with the human's voice) and JAR-91 (wake word with the human's takes) replace them.

The reference machine (Intel i5-3470) is where Jarvis must work, not where the specification's figures are judged: every time below is an estimate for that machine, and none is a pass or a fail of a spec figure.

## What runs

The chain is the product's, assembled by `Jarvis::assemble` on `SystemVoice`, with only the two ends replaced (`crates/jarvis-shell/src-tauri/tests/voice_chain.rs`):

- **Microphone and loudspeaker**: a `Room` (`tests/support/room.rs`). Its microphone is an `AudioBackend` that delivers 10 ms periods at real-time pace: the clip being said, plus what the loudspeaker played, at a gain of 0.25 (-12 dB), as the echo. Its loudspeaker is an `AudioOutput` that renders at real-time pace, notes each sentence's first sound and its cut, and records both sides.
- **Real models**, from `JARVIS_TEST_MODELS` as `jarvis-models fetch` fills it: echo cancellation (AEC3, `sonora`), Silero VAD v6.3, openWakeWord with `jarvis.onnx` (release `models-wakeword-v1`, threshold 0.5, the default when these runs were made; #105 has since made the default 0.98, see « Woke » below), the call rule (`Addressing`, JAR-95), Nemotron 3.5 streaming int8, the `Endpointer`, the `EchoFilter`, the orchestrator and the speaker with Coqui VITS for French (the voice of `models.lock` on `main`).
- **A fake llama-server** answering every request with four fixed sentences (in English when the system prompt asks for English), at once: the first word measures the voice, not a model.
- **Not yet plugged in**: Pocket TTS as Jarvis's voice (#106, open), so English answers are silent (`voice unavailable lang=En … needs an engine this build does not run`); the personal verifier (JAR-130).

The test is in the `jarvis-shell` test binary `voice_chain`, `#[ignore]`, run by name in the `speech-recognition-model` test-group. How to run it:

```sh
export JARVIS_TEST_MODELS=…/models ORT_DYLIB_PATH=…/libonnxruntime.so.1.32.0 \
       JARVIS_TEST_VOICE_CLIPS=…/clips JARVIS_TEST_VOICE_BACKGROUND=…/background-30min.wav \
       JARVIS_TEST_VOICE_OUT=…/out
cargo nextest run -p jarvis-shell --test voice_chain --run-ignored only \
    -E 'test(a_request_its_follow_up_and_a_stop_go_through_the_real_chain)'
```

`a_synthetic_corpus_goes_through_the_real_chain` and `background_speech_without_the_wake_word_counts_false_wakes` run the same way; they write `corpus.json` and `background.json` into `JARVIS_TEST_VOICE_OUT`, and `scripts/voice-chain/summary.py` makes the tables below.

## Speech

- **Requests**: 20 French and 20 English (`scripts/voice-chain/requests-{fr,en}.jsonl`), each opened by the name: « Jarvis ! Quelle heure est-il ? », « Jarvis, what time is it? »; a follow-up per language and two « stop » each. Synthesized by `jarvis-bench tts --engine kyutai-pocket` with the voices estelle (French) and azelma (English), then turned to 16 kHz clips trimmed to their speech (`scripts/voice-chain/clips.py`). No recording of the human is used.
- **The scenario's take**: Pocket says « Jarvis » differently at each run. Of 15 takes of the scenario's request, `scripts/voice-chain/score.py` (the wake word model offline) and `jarvis-bench stt` (Nemotron alone) both heard the name in a few only; the scenario uses one that both hear, so it tests the chain and not one take's recall. Written « Jarvisse » (the wake word data's French spelling, JAR-89), estelle's takes scored 0.01 to 0.98 and Nemotron wrote « Javis », « J'avais », « Gervi Skeller »; « Jarvis ! » first in the sentence did best.
- **Background**: 30.1 min of read speech without « Jarvis » (FLEURS French dev and mini-LibriSpeech, `clips.py background`).

## Measures

Times run from the end of the clip said (the room's last sample of it), on the test's clock:

- **Woke**: `listen.state` became `active` within 3 s of the end of the clip.
- **Final text**: `turn.started` with the voice's text.
- **First sound**: the loudspeaker's first rendered period of the answer, not `tts.started` (AGENTS.md: time a sound from the device that renders it).
- **« stop »**: said 3 s after the answer's first sound; counted when the loudspeaker's sentence was cut, from the end of « stop » to the cut. The fake model ends its turn as soon as its text is sent, so « stop » cuts the voice, not a turn.
- **WER**: of the final text against the request without the name (the call rule hands the core the request alone), after `jarvis-bench`'s normalization.

## Results

### The scenario

« Jarvis ! Quelle heure est-il ? », then « Et quel temps fera-t-il demain ? » without the name once the answer has ended, then « Stop, arrête. » 3 s into the second answer (`a_request_its_follow_up_and_a_stop_go_through_the_real_chain`). Typical run, 02:13 to 02:27:

| Step | Result |
|---|---|
| Start, `Jarvis::start` to the voice and the model ready | 4.8 to 5.2 s (models in the page cache; Nemotron read from disk takes 17.5 s more, JAR-96) |
| Wake word | fired at 0.995, `listen.state` `active` 1.86 s after the end of the request |
| Request | « quelle heure est-il », final text 1.86 s after the end of speech, 0 word errors |
| First sound | 2.05 s after the end of speech (the fake model answers at once) |
| Follow-up, no wake word | « Et quel temps fera-t-il demain », final text 1.15 to 1.42 s, first sound 1.33 to 1.58 s |
| « stop » | **not heard**: the answer played to its end in the 7 runs where « stop » was said (5 at 1.5 s into the answer, 2 at 3 s) |

### The corpus

Two runs of the 40 requests (`a_synthetic_corpus_goes_through_the_real_chain`), back to rest (`listen.stop`) between requests. The FR « stop » is « Stop, arrête. » (0.68 s), the EN one « Stop, stop that. » (1.24 s). Times in seconds from the end of speech, median / 90th percentile, over the requests that woke Jarvis.

| Run | Language | Woke (chain) | Woke offline (score ≥ 0.5) | WER of the woken | Final text | First sound | « stop » cut | Cut after the end of « stop » |
|---|---|--:|--:|--:|--:|--:|--:|--:|
| 1, 02:28 (machine 46 % idle) | fr | 11 of 20 | 18 | 14.9 % (10/67) | 1.47 / 2.13 | 1.69 / 2.32 | 1 of 11 | 0.35 |
| | en | 16 of 20 | 18 | 3.6 % (3/84) | 1.28 / 2.77 | 1.37 / 2.52 | 3 of 4 | 1.50 / 1.64 |
| 2, 03:19 (31 % idle, load 3.7) | fr | 17 of 20 | 18 | 8.6 % (9/105) | 1.88 / 3.71 | 2.07 / 4.06 | 2 of 17 | 2.80 / 3.55 |
| | en | 18 of 20 | 18 | 11.6 % (11/95) | 2.04 / 3.15 | 2.22 / 3.43 | 4 of 5 | 0.73 / 1.11 |

- **First sound and « stop » in English** count only the English requests Nemotron wrote as French: the turn takes the transcript's language, and English has no voice in this build, so an English answer is silent (`NoVoice`) until Pocket TTS (#106) is merged. With the fake model the first sound is the first word heard of ENF-01 minus the model; its median, 1.4 to 2.2 s, is an estimate for the i5 under load, not a measure of ENF-01.
- **WER** counts only the requests that woke Jarvis, against the request without the name. The errors are cut ends (« baisse le volume de la », « turn off the living », « add milk to the shot ») and Nemotron's own (« met un minute heure », « rappelle-mod »); the cut ends come with dropped microphone audio (below).
- **Woke** depends on the run more than on the clip: the same clip woke Jarvis in one run and not in the other (fr-04, fr-07, fr-13, fr-14, fr-19 in run 1; fr-02, fr-13, en-15 in run 2). Two clips under 0.5 offline woke Jarvis in the chain (fr-08 at 0.477, en-13 at 0.243): the chain hears them after the echo canceller and Silero, not alone. The call rule refused 2 of the 39 wake word firings of run 2 (`the wake word fired, no call heard`). At the default of 0.98 that #105 set after these runs, 13 of the 20 French requests and 15 of the 20 English ones score above it offline (fr-scenario: 0.995), so the chain would wake on fewer of them; the corpus was not run again at 0.98. The background's 0 false wakes at 0.5 hold a fortiori.

### Background speech

30.1 min of read speech without « Jarvis », played once into the chain at rest (`background_speech_without_the_wake_word_counts_false_wakes`, 02:49 to 03:19, machine 55 % idle, load 2.1): **0 false wakes**, 0 turns started, over 0.50 h. One run of 30 min bounds the rate loosely: §6.1's target, fewer than 1 false wake per hour, needs hours of background to be checked (JAR-91).

## What the recette found

### The voice said `ready` before it could hear (fixed)

`voice.health ready` went out and the microphone opened while the listening thread still loaded Nemotron (17.5 s on the reference machine, JAR-96): the capture ring (1 s) filled, its newest audio was dropped, and the first request said after `ready` was lost. No test with a fake recognizer could show it, since a fake loads at once. The thread now loads the recognizer, then opens the microphone, and `start` waits for both; the voice speaks meanwhile (`the_voice_is_ready_once_the_recognizer_has_loaded_and_speaks_meanwhile`, AGENTS.md).

### The listening thread falls behind the microphone while Jarvis answers (open)

Every run dropped microphone audio: run 1, 26.9 s over 49 drops in 20 min, up to 2.8 s at once; run 2, 46.5 s over 96 drops, up to 3.6 s at once; even the background run dropped 9 times at rest, once 2.0 s while another bench ran Nemotron at nice 19. A drop takes the end of a request (the cut transcripts above), the wake word's audio, or the whole « stop ».

- **Why**: the capture ring holds 1 s (`CAPTURE_BUFFER`, JAR-110, proposed), less than one Nemotron chunk (1.12 s), and decoding a chunk took about one second of CPU under load (real-time factor 0.94 on this machine with other workers, `jarvis-bench stt` the same night). The listening thread decodes on the thread that reads the microphone (JAR-126 bounds each step to one chunk, but not its time), while the synthesis of the answer takes two more cores: sampled per thread, `jarvis-listen` and its ONNX Runtime threads took 170 % of a core and the synthesis 95 % in the second after a request.
- **The machine**: 4 cores; a headless Chromium (`--type=gpu-process`, running for 20 h) took a whole core during every measure, other workers compiled, and the container gives no voice priority (no `CAP_SYS_NICE`, no rtkit: `the system kept the voice thread's priority after=Nice(0)`). The product raises its voice threads (ADR-0035); here they ran at the load's priority.
- **Proposal, for the human**: a capture ring that covers a chunk's decoding under load, not one second.

  Tried, not committed: the same corpus with a 4 s ring (`CAPTURE_BUFFER`, 03:44 to 04:03, machine 37 % idle, load 3.5, as in run 2):

  | Ring | Microphone audio dropped | FR woke | FR WER | FR « stop » cut | EN woke | EN WER | EN « stop » cut |
  |---|--:|--:|--:|--:|--:|--:|--:|
  | 1 s, run 2 | 46.5 s, 96 drops, 3.64 s at most | 17 of 20 | 8.6 % | 2 of 17 | 18 of 20 | 11.6 % | 4 of 5 |
  | 4 s | 1.7 s, 4 drops, 0.77 s at most | 15 of 20 | 12.6 % | 5 of 15 | 17 of 20 | 2.3 % | 4 of 6 |

  A longer ring removes most drops and the truncated English transcripts; the short French « stop » stays the weak case (below). The speech detector's history grows with the ring (22.7 s to 25.7 s). The ring's length is the human's to choose: 1 s is JAR-110's proposal in the numbers table.

### A short French « stop » over Jarvis gives no text (open)

« Stop, stop that. » (1.24 s) cut the voice in 7 of 9 runs where it was said over French; « Stop, arrête. » (0.68 s) in 3 of 28, and never in the scenario. `Hearing` saw the user speak over Jarvis (`the user speaks over Jarvis`), but Nemotron gave no text for the short word under the echo's residue, so no barge-in: a barge-in comes from words, never from detected speech alone (ADR-0043). Offline, Nemotron hears the same clip alone as « Top arrêt ». JAR-118 measures « stop » with the human's voice; this is the case to look at first.

## To replace

| Number here | Replaced by |
|---|---|
| Final text, first sound, the wake word's delay | JAR-117: the human's voice, on the tower and the i5 |
| « stop » and barge-in | JAR-118: the human's voice |
| Wake rate and false wakes | JAR-91: the human's takes and hours of real background |
