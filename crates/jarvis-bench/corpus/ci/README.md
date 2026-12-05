# CI corpus of jarvis-bench

Six short utterances, in French and English, that the tests of `jarvis-bench`
replay with the fake engine, and that a real engine can be run on to check it
works. Too small to rank models: the acceptance corpus is recorded by a person
and stays out of the repository (JAR-76).

| File | Lang | Text |
|---|---|---|
| `fr-timer.wav` | fr | Jarvis, mets un minuteur de 3 minutes. |
| `fr-reminder.wav` | fr | Rappelle-moi d'appeler Claire demain à 9 heures. |
| `fr-lights.wav` | fr | Éteins la lumière du salon, s'il te plaît. |
| `fr-two-requests.wav` | fr | Jarvis. / Quelle heure est-il à Montréal ? (two utterances, 1.5 s apart) |
| `en-weather.wav` | en | Jarvis, what is the weather like tomorrow? |

16 kHz, mono, 16-bit. Each file has 0.5 s of silence before the speech and
1.0 s after; `reference.jsonl` gives the bounds of the speech.

## Origin and licenses

Synthesized on 2026-12-05 by `../generate.sh` with
[Piper](https://github.com/rhasspy/piper) 2023.11.14-2 and two voices of
[rhasspy/piper-voices](https://huggingface.co/rhasspy/piper-voices) v1.0.0
(MIT), then trimmed and resampled with sox. No real person's voice is
recorded here.

| Voice | Used for | Training data and its license |
|---|---|---|
| `fr_FR-siwis-medium` | French | [SIWIS French Speech Synthesis Database](https://datashare.is.ed.ac.uk/handle/10283/2353), CC BY 4.0; fine-tuned from Piper's `en_US-lessac-medium` |
| `en_US-kristin-medium` | English | Recordings from [LibriVox](https://librivox.org), public domain; trained from scratch |

The French utterances are synthesized with a voice trained on the SIWIS
database by Pierre-Edouard Honnet, Alexandros Lazaridis, Philip N. Garner and
Junichi Yamagishi (Idiap Research Institute, University of Edinburgh), used
under [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).

## SHA-256

```text
e43549432478c910d5178cd85f1dba39c4c3dd10abf54c1dcd3a3b2fb39526ae  en-weather.wav
a5a6644d50b2faabd47052452b0ef12939d49d5ae2c830bb5261413d34012878  fr-lights.wav
0bc69116e54f9ed223821c33125bd7db6422308aebddfd14792ebdc83bc012f8  fr-reminder.wav
3b3de1c8395bba764ef95caaf532e2a7a91c3adc61af3529477646ec7c07ad2d  fr-timer.wav
e0d6466b17408fab495d7aef3e62d5fc8c9c10faa9d3a3ff89055c27a27f0837  fr-two-requests.wav
a154deb042cb4d07e52e909ccd64728b07b12f761fc4ee401c1e0f7f898ab412  reference.jsonl
```

Piper's output can change with its version or the processor: a regenerated
corpus gets new digests here and new bounds in `reference.jsonl`.
