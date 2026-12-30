# ADR-0100: Three recognition models to choose from: Nemotron's stream alone, or with a second pass by Canary or Parakeet

- Status: Proposed; the word rules of point 4 superseded by [ADR-0211](ADR-0211-second-pass-text-replaces-the-stream-s.md)
- Date: 2026-12-14
- Ticket: JAR-419
- Amends: point 1 of [ADR-0034](ADR-0034-voice-models.md) (Nemotron 3.5 ASR Streaming, one model for French and English): Nemotron stays the stream, and the medium and heavy models add a second pass. The rest of ADR-0034 stands.

## Context

Nemotron 3.5 ASR Streaming 1.12 s int8 (ADR-0034) runs in real time on two threads, but misreads too many requests: 10.7 % WER on 100 French sentences of FLEURS, 9.2 % on 40 English ones ([stt-models.md](../research/stt-models.md)). A more accurate recognition is needed, still in real time on two threads, as a choice among three models: light, medium, heavy.

No other streaming model that sherpa-onnx reads speaks French and English. Nemotron's other exports do not help: its beam search gains 0.6 point in French (10.1 %), 8 paths no more than 4, and its full-precision export (2.6 GB) none (10.3 %). Two offline models do: Canary 180M Flash (7.6 % in French, 5.2 % in English) and Parakeet TDT 0.6B v3 (7.3 % and 4.5 %), both CC-BY-4.0, both well under real time on two threads (RTF 0.15 and 0.11, Ryzen 5 5500X3D). An offline model cannot follow the microphone: it reads a whole piece of audio.

## Decision

1. `CoreSettings::recognition_model` (`RecognitionModel`: `light`, `medium`, `heavy`), light by default, set in « Écoute et mémoire » and at the journey's microphone step, and by the settings tool.
2. Nemotron's stream always follows the microphone, whatever the choice: it ends each utterance, hears « Jarvis » at rest, recovers the short answers and lets the user cut Jarvis.
3. Medium and heavy add a second pass: once the stream has ended a request, an offline model transcribes the request's whole audio again on the listening thread (`SttEngine::retranscribe`, `TwoPass`, `SecondPass`), and its text is the request. Medium is Canary 180M Flash, told the language of the settings (ADR-0090); heavy is Parakeet TDT 0.6B v3, which finds the language itself. Both int8, 2 threads.
4. The second pass is skipped, and the stream's text stands, for a text of fewer than 3 words (the short answers, which their rules read in the stream's language), a text that is nothing but stop phrases (`jarvis_protocol::stop_words`) and Jarvis's name (a stop is obeyed without waiting, JAR-652; at rest, also a call whose request is only that), an utterance longer than 8 s, an utterance that began on Jarvis's echo or had his words taken out, and at rest for anything but a call with a request.
5. The light model is installed with the listening models. The other two are in `models.lock` with `app = "listening"`, and the installer lists the one chosen only (`SelectedModels::with_recognition`). A change of the setting stops the download under way and starts the new one (`RecognitionChoice::follow`, `ModelInstaller::reselect`); the light model transcribes alone until it is installed, then the listening thread swaps its recognizer (`VoiceServiceClient::listening_installed`). No restart.

## Consequences

- A request read by the medium or heavy model has a third fewer errors on FLEURS, in French and in English.
- The request reaches the core later: the second pass takes about a tenth of the request's length (0.3 s for a request of 3 s with Parakeet, 0.5 s with Canary), about 1.2 s at 8 s of audio, on the listening thread. The microphone's ring holds 4 s meanwhile, so no audio is lost; on the i5-3470 reference machine, not measured, the margin is smaller. It counts against ENF-01.
- Memory: Canary adds about 0.5 GB, Parakeet about 1 GB, beside Nemotron.
- Parakeet may write a request in the other language when the user mixes them; Canary is told the language and does not.
- The words of the wake (« Jarvis ») and of the short answers keep their measured rules, which read Nemotron's text.

## Sources

- [research/stt-models.md](../research/stt-models.md): the candidates, their licenses and the measures on the reference machine.
- sherpa-onnx 2.0.3: `OfflineRecognizer` (`sherpa-onnx/src/offline_asr.rs`), the Canary stream options `src_lang` and `tgt_lang` (`offline-recognizer-canary-impl.h`).
- [NVIDIA Canary 180M Flash](https://huggingface.co/nvidia/canary-180m-flash), [NVIDIA Parakeet TDT 0.6B v3](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v3): CC-BY-4.0.
