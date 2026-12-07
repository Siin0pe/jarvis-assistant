"""Clips for the voice chain run on a file microphone (JAR-139).

Turns the WAV files `jarvis-bench tts --wav-out` wrote for the requests
(Kyutai's Pocket TTS, 24 kHz) into 16 kHz mono clips trimmed to their
speech, with a `clips.jsonl` index the test reads, and builds the
background speech without « Jarvis » that counts false wakes.

    python clips.py requests <answers.jsonl> <tts wav folder> <out folder>
    python clips.py add <wav> <out folder> <name> <kind> <lang> <text>
    python clips.py background <minutes> <out.wav> <folder of 16 kHz WAV>...

`add` puts one take in the index, as the ticket's scenario (kind
`scenario`): a take of « Jarvis ! Quelle heure est-il ? » that the wake word
model and Nemotron both hear offline, so the scenario tests the chain, not
one take's recall (JAR-139).

Needs numpy, scipy and soundfile (the wake word venv has them). The input
recordings are never committed.
"""

import json
import sys
from math import gcd
from pathlib import Path

import numpy as np
import soundfile
from scipy.signal import resample_poly

RATE = 16_000
# A frame is speech when its RMS is above this share of the clip's peak
# RMS; the clip keeps 50 ms on each side.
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


def kind(text):
    lowered = text.lower()
    if lowered.startswith("stop"):
        return "stop"
    if lowered.startswith("jarvis"):
        return "request"
    return "follow-up"


def requests(answers, wav_dir, out):
    out.mkdir(parents=True, exist_ok=True)
    wavs = sorted(wav_dir.glob("*.wav"))
    lines = [json.loads(line) for line in answers.read_text().splitlines() if line.strip()]
    if len(wavs) != len(lines):
        sys.exit(f"{len(lines)} answers but {len(wavs)} WAV files in {wav_dir}")
    index = []
    for i, (line, wav) in enumerate(zip(lines, wavs)):
        samples, rate = soundfile.read(wav, dtype="float32")
        clip = trim(to_16k(samples, rate))
        peak = float(np.abs(clip).max())
        if peak > 0.99:
            clip = clip * (0.9 / peak)
        name = f"{line['lang']}-{i:02}.wav"
        soundfile.write(out / name, clip, RATE, subtype="PCM_16")
        text = " ".join(line["sentences"]).replace("Jarvisse", "Jarvis")
        index.append({"file": name, "lang": line["lang"], "kind": kind(text), "text": text,
                      "seconds": round(len(clip) / RATE, 3)})
    with open(out / "clips.jsonl", "a") as f:
        for entry in index:
            f.write(json.dumps(entry, ensure_ascii=False) + "\n")


def add(wav, out, name, kind_, lang, text):
    samples, rate = soundfile.read(wav, dtype="float32")
    clip = trim(to_16k(samples, rate))
    soundfile.write(out / name, clip, RATE, subtype="PCM_16")
    with open(out / "clips.jsonl", "a") as f:
        entry = {"file": name, "lang": lang, "kind": kind_, "text": text, "seconds": round(len(clip) / RATE, 3)}
        f.write(json.dumps(entry, ensure_ascii=False) + "\n")


def background(minutes, out, folders):
    """Equal shares of each folder, files in name order, 0.5 s apart."""
    share = minutes * 60 * RATE // len(folders)
    gap = np.zeros(RATE // 2, dtype=np.float32)
    parts = []
    for folder in folders:
        taken = 0
        for wav in sorted(Path(folder).glob("*.wav")):
            if taken >= share:
                break
            samples, rate = soundfile.read(wav, dtype="float32")
            clip = to_16k(samples, rate)
            parts += [clip, gap]
            taken += len(clip) + len(gap)
        if taken < share:
            sys.exit(f"{folder} holds {taken / RATE / 60:.1f} min, {share / RATE / 60:.1f} asked")
    soundfile.write(out, np.concatenate(parts), RATE, subtype="PCM_16")


if __name__ == "__main__":
    if sys.argv[1] == "requests":
        requests(Path(sys.argv[2]), Path(sys.argv[3]), Path(sys.argv[4]))
    elif sys.argv[1] == "add":
        add(Path(sys.argv[2]), Path(sys.argv[3]), *sys.argv[4:8])
    elif sys.argv[1] == "background":
        background(float(sys.argv[2]), Path(sys.argv[3]), sys.argv[4:])
    else:
        sys.exit(__doc__)
