# ADR-0037: The wake word's feature models are rebuilt from Google's Apache-2.0 weights and torchaudio

- Status: Superseded by [ADR-0080](ADR-0080-wake-by-transcript.md)
- Date: 2026-12-06
- Ticket: JAR-90

## Context

openWakeWord runs three ONNX models in a row. The first two compute features and are shared by
every wake word: `melspectrogram.onnx` gives the log-mel spectrogram, and `embedding_model.onnx`
gives a 96-value vector every 80 ms. The third is the classifier trained for one word.

openWakeWord's README licenses its code under Apache 2.0 and its « pre-trained models » under
CC BY-NC-SA 4.0, and does not say whether the two feature files are among them. By their origin,
neither holds non-commercial data: the embedding re-implements Google's `speech_embedding` module
(Apache 2.0 on Kaggle), and the mel spectrogram is a fixed transform with no learned weights. A
non-commercial licence is refused, and so is an unclear one.

## Decision

The two feature files are built from sources whose licence is plain, with outputs equal to
openWakeWord v0.5.1's on the same input:

- **`melspectrogram.onnx`**: torch (BSD-3-Clause) supplies the Hann window and torchaudio
  (BSD-2-Clause) the mel filterbank, with v0.5.1's fixed parameters (512-point DFT every 160
  samples, 32 bands from 60 to 3,800 Hz, 10·log10 floored at 80 dB below the batch's peak).
- **`embedding_model.onnx`**: Google's `speech_embedding` v1 weights, laid out as the layers of
  Google's graph, without the ReLU after the first convolution, as in v0.5.1.
- Input and output names, shapes and opset (13) are v0.5.1's.

The largest gap of the whole chain to v0.5.1's files, on 26 clips, is 1.9e-4 (relative 3.4e-6).

## Consequences

- Wake word features rest on Apache-2.0 weights and BSD code only.
- Jarvis wakes on its name read in the speech recognizer's transcript ([ADR-0080](ADR-0080-wake-by-transcript.md)),
  so it runs no feature model and ships none.

## Sources

- [openWakeWord README](https://github.com/dscripka/openWakeWord/blob/main/README.md) (« License »,
  « Model Architecture »), [LICENSE](https://github.com/dscripka/openWakeWord/blob/main/LICENSE)
  (Apache 2.0), [conversion notebook](https://github.com/dscripka/openWakeWord/blob/main/notebooks/converting_google_speech_embedding_model.ipynb).
- [Google `speech_embedding` on Kaggle](https://www.kaggle.com/models/google/speech-embedding)
  (Apache 2.0); paper « Training Keyword Spotters with Limited and Synthesized Speech Data »
  (arXiv 2002.01322).
- [torch](https://github.com/pytorch/pytorch) (BSD-3-Clause) and [torchaudio](https://github.com/pytorch/audio) (BSD-2-Clause).
