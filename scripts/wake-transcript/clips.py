"""Synthetic clips for the wake by the name in the transcript (JAR-91, ADR-0080).

`corpus.tsv` lists the sentences, tab-separated: language, what is expected
(`call`, `mention` or `none`) and the text. The speech comes from the voices
`jarvis-bench tts` already runs (Kyutai's Pocket TTS predefined voices, the
Coqui CSS10 VITS voice): no voice is cloned, no recording of a person is
used, and no audio is committed.

    python clips.py answers <corpus.tsv> <lang> <spelling> <answers.jsonl>
    python clips.py clips <corpus.tsv> <lang> <voice> <tts wav folder> <out folder>
    python clips.py gen <metadata.jsonl> <clips root> <count> <out folder>

`answers` writes the bench's answers for one language, « Jarvis » written
`spelling` (a French voice may need « Jarvisse » to say it, JAR-89).
`clips` turns the WAV files `jarvis-bench tts --wav-out` wrote for them into
16 kHz mono clips trimmed to their speech, appended to `clips.tsv`, the index
`tests/wake_transcript_model.rs` reads. `gen` takes `count` positives and
`count` negatives of an earlier synthetic wake word set (`metadata.jsonl`:
`label`, `lang`, `text`, `voice`, `file`), read only.

Needs numpy, scipy and soundfile.
"""

import json
import random
import sys
from math import gcd
from pathlib import Path

import numpy as np
import soundfile
from scipy.signal import resample_poly

RATE = 16_000
# A frame is speech when its RMS is above this share of the clip's peak RMS;
# the clip keeps 50 ms on each side (scripts/voice-chain/clips.py).
SPEECH_SHARE = 0.05
FRAME = 160
MARGIN = 800


def to_16k(samples, rate):
    if samples.ndim > 1:
        samples = samples.mean(axis=1)
    if rate != RATE:
        common = gcd(rate, RATE)
        samples = resample_poly(samples, RATE // common, rate // common)
    return samples.astype(np.float32)


def trim(samples):
    frames = len(samples) // FRAME
    if frames == 0:
        return samples
    rms = np.sqrt((samples[: frames * FRAME].reshape(frames, FRAME) ** 2).mean(axis=1))
    loud = np.nonzero(rms > rms.max() * SPEECH_SHARE)[0]
    start = max(loud[0] * FRAME - MARGIN, 0)
    end = min((loud[-1] + 1) * FRAME + MARGIN, len(samples))
    return samples[start:end]


def corpus(path, lang):
    rows = []
    for line in Path(path).read_text(encoding="utf-8").splitlines():
        if not line.strip():
            continue
        row_lang, expect, text = line.split("\t")
        if row_lang == lang:
            rows.append((expect, text))
    return rows


def answers(path, lang, spelling, out):
    with open(out, "w", encoding="utf-8") as f:
        for _, text in corpus(path, lang):
            sentence = text.replace("Jarvis", spelling)
            f.write(json.dumps({"lang": lang, "sentences": [sentence]}, ensure_ascii=False) + "\n")


def write_clip(samples, rate, out, name):
    clip = trim(to_16k(samples, rate))
    peak = float(np.abs(clip).max())
    if peak > 0.99:
        clip = clip * (0.9 / peak)
    soundfile.write(out / name, clip, RATE, subtype="PCM_16")


def clips(path, lang, voice, wav_dir, out):
    out.mkdir(parents=True, exist_ok=True)
    rows = corpus(path, lang)
    wavs = sorted(wav_dir.glob("*.wav"))
    if len(wavs) != len(rows):
        sys.exit(f"{len(rows)} sentences but {len(wavs)} WAV files in {wav_dir}")
    with open(out / "clips.tsv", "a", encoding="utf-8") as index:
        for i, ((expect, text), wav) in enumerate(zip(rows, wavs)):
            samples, rate = soundfile.read(wav, dtype="float32")
            name = f"{voice}-{lang}-{i:02}.wav"
            write_clip(samples, rate, out, name)
            index.write(f"{name}\t{lang}\t{voice}\t{expect}\t{text}\n")


def gen(metadata, root, count, out):
    out.mkdir(parents=True, exist_ok=True)
    rows = [json.loads(line) for line in Path(metadata).read_text(encoding="utf-8").splitlines() if line.strip()]
    picked = random.Random(91)
    with open(out / "clips.tsv", "a", encoding="utf-8") as index:
        for label, expect in (("positive", "call"), ("negative", "none")):
            chosen = picked.sample([r for r in rows if r["label"] == label], count)
            for i, row in enumerate(chosen):
                samples, rate = soundfile.read(Path(root) / row["file"].replace("\\", "/"), dtype="float32")
                name = f"gen-{label}-{i:03}.wav"
                write_clip(samples, rate, out, name)
                index.write(f"{name}\t{row['lang']}\tgen-{row['voice']}\t{expect}\t{row['text']}\n")


if __name__ == "__main__":
    if sys.argv[1] == "answers":
        answers(sys.argv[2], sys.argv[3], sys.argv[4], sys.argv[5])
    elif sys.argv[1] == "clips":
        clips(sys.argv[2], sys.argv[3], sys.argv[4], Path(sys.argv[5]), Path(sys.argv[6]))
    elif sys.argv[1] == "gen":
        gen(sys.argv[2], sys.argv[3], int(sys.argv[4]), Path(sys.argv[5]))
    else:
        sys.exit(__doc__)
