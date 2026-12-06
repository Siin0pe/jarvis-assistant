# ADR-0037: The wake word's feature models are rebuilt from Google's Apache-2.0 weights and torchaudio

- Status: Proposed
- Date: 2026-12-06
- Ticket: JAR-90
- Decided by: the human, through the orchestrator, 2026-12-06 (option 2 of JAR-90's licence report)

## Context

openWakeWord runs three ONNX models in a row. The first two compute features and are shared by
every wake word: `melspectrogram.onnx` gives the log-mel spectrogram, and `embedding_model.onnx`
gives a 96-value vector every 80 ms. The third is the classifier, which JAR-90 trains for « Jarvis ».

The licence of the two shared files is unclear. Checked on 2026-12-06:

- openWakeWord's README says: « All of the code in this repository is licensed under the Apache
  2.0 license. All of the included pre-trained models are licensed under the Creative Commons
  Attribution-NonCommercial-ShareAlike 4.0 International license due to the inclusion of datasets
  with unknown or restrictive licensing as part of the training data. »
- The README never says whether the two feature files are among those « pre-trained models ».
- Five issues ask exactly this for the same files (the same SHA-256), and the author has answered
  none of them: #313 (January 2026), #338, #346, #348 and #357 (October 2026). The last commit is from
  2025-12-30.
- By their origin, neither file holds non-commercial data:
  - the embedding re-implements Google's `speech_embedding` module, which Kaggle lists under
    Apache 2.0. openWakeWord's Apache-2.0 notebook (`converting_google_speech_embedding_model.ipynb`)
    copies its weights with `set_weights`;
  - the mel spectrogram is a fixed transform with no learned weights, « an ONNX implementation of
    Torch's melspectrogram function » (torchlibrosa, MIT).
- `models.lock` records the v0.5.1 files as « CC-BY-NC-SA-4.0 (pre-trained models;
  non-commercial) ».

A non-commercial licence is refused, and the human does not want to run on an unclear one.

## Decision

Jarvis builds both files itself, from sources whose licence is plain. The build is
`scripts/wakeword/feature_models.py`, with `extract_google.py` and the `feature-models` command. The
outputs equal v0.5.1's on the same input, so the wake word data and models stay compatible.

- **`melspectrogram.onnx`**: torch 2.15.0 (BSD-3-Clause) supplies the Hann window
  (`torch.hann_window(400)`, centred in 512 points), and torchaudio 2.11.1 (BSD-2-Clause) the mel
  filterbank (`melscale_fbanks`, 32 bands from 60 to 3,800 Hz, Slaney scale and norm). The values are openWakeWord v0.5.1's fixed
  parameters, read from its graph:
  - a 512-point DFT, computed as two convolutions, every 160 samples, with no centring;
  - power, then 10·log10, floored at 80 dB below the peak of the whole batch. v0.5.1's graph takes
    the batch's peak (`ReduceMax` over every axis); torchaudio's `AmplitudeToDB` takes each clip's,
    so it is not used: with a loud and a quiet clip in one call, the quiet one's features differ by
    up to 3.4 dB (found in review).

  torchaudio's `MelSpectrogram` itself does not export: the legacy ONNX exporter has no complex
  STFT. A test checks that the convolutions equal that transform on one clip.
- **`embedding_model.onnx`**: Google's `speech_embedding` v1 weights, from the Kaggle archive
  `google/speech-embedding/tensorFlow1/speech-embedding/1` (Apache 2.0, SHA-256
  `0f626c42…0da27f`), read with TensorFlow in a throwaway environment. They are laid out as the
  layers of Google's own graph (`MudpuppyLite`): 19 convolutions with batch norm, a leaky slope of
  0.2, a floor at −0.4, and five max-poolings. One difference from Google's graph, kept on
  purpose: no ReLU after the first convolution. openWakeWord v0.5.1 has none (its graph goes from
  that convolution, with the batch norm folded in, straight to the leaky ReLU), and every
  openWakeWord classifier is trained on v0.5.1's features.
- Input and output names, shapes and opset (13) are v0.5.1's (`input` → `output`;
  `input_1` → `conv2d_19`), so a reader of the v0.5.1 files reads ours.
- Both files are listed in `models.lock` as `jarvis-wakeword-features`, with their SHA-256. The
  export is reproducible byte for byte with torch 2.15.0+cpu, torchaudio 2.11.1+cpu and onnx 1.23.2,
  and `feature-models` refuses a build whose digest differs.

Measured on 2026-12-06:

| Check | Inputs | Largest gap |
|---|---|---|
| Our embedding vs Google's TensorFlow graph (with its first ReLU) | 200 windows of real clips' log-mel | 7.1e-5 (relative 1.1e-6) |
| Our embedding vs v0.5.1's `embedding_model.onnx` | the same 200 windows | 1.0e-4 |
| Our mel vs v0.5.1's `melspectrogram.onnx`, on the `x/10 + 2` scale openWakeWord feeds on | 20 generated clips and 6 background files | 3.6e-5 |
| Our mel vs v0.5.1's, in dB, one call with a clip at amplitude 3,000 and one at 3 | random noise | 3.8e-5 |
| Whole chain (our mel and embedding vs v0.5.1's) | the same 26 files | 1.9e-4 (relative 3.4e-6) |

Without our change (Google's first ReLU kept), the gap to v0.5.1 is 15.1 (relative 0.23): that is
how the missing ReLU was found.

## Consequences

- Wake word features rest on Apache-2.0 weights and BSD-3-Clause and BSD-2-Clause code only. The
  attribution these licences ask for goes with the files: Google's `speech_embedding` (Kaggle),
  openWakeWord (David Scripka) for the architecture and the notebook, torch and torchaudio.
- Classifiers trained by openWakeWord's tools (on v0.5.1's features) and those of JAR-90 run on
  our files unchanged. Gaps of the order of 1e-4 on embeddings of magnitude around 60 change no
  score in practice.
- The v0.5.1 files stay in `models.lock` (`openwakeword-hey-jarvis`) only for comparison: no Jarvis
  binary loads them.
- Building again needs TensorFlow once, about 1.5 GB, in an environment deleted afterwards. The
  other scripts never import it.

## Sources

- [openWakeWord README](https://github.com/dscripka/openWakeWord/blob/main/README.md) (« License »,
  « Model Architecture »), [LICENSE](https://github.com/dscripka/openWakeWord/blob/main/LICENSE)
  (Apache 2.0), [conversion notebook](https://github.com/dscripka/openWakeWord/blob/main/notebooks/converting_google_speech_embedding_model.ipynb).
- Issues [#313](https://github.com/dscripka/openWakeWord/issues/313),
  [#338](https://github.com/dscripka/openWakeWord/issues/338),
  [#346](https://github.com/dscripka/openWakeWord/issues/346),
  [#348](https://github.com/dscripka/openWakeWord/issues/348),
  [#357](https://github.com/dscripka/openWakeWord/issues/357): no answer from the author by
  2026-12-06.
- [Google `speech_embedding` on Kaggle](https://www.kaggle.com/models/google/speech-embedding): the
  model API gives `licenseName: Apache 2.0`; publication 2020-10-06; paper « Training Keyword
  Spotters with Limited and Synthesized Speech Data » (arXiv 2002.01322).
- [torch](https://github.com/pytorch/pytorch) (BSD-3-Clause) and [torchaudio](https://github.com/pytorch/audio) (BSD-2-Clause), GitHub licence API;
  [torchlibrosa](https://github.com/qiuqiangkong/torchlibrosa) (MIT).
- [ADR-0040](ADR-0040-ort-release-candidate-for-the-wake-word.md): the runtime that loads these files.
