#!/usr/bin/env python3
"""Builds a one-voice bench corpus from two-track meeting corpora (JAR-85).

Kobi's corpora (`~/Kobi-bench/corpus/{fr,en}`, synthetic, and
`~/Kobi-bench/corpus-reel-fr/<meeting>`, from SUMM-RE, CC BY-SA 4.0) hold a
`moi.wav` track, an `eux.wav` track and a `reference.jsonl` with one line per
segment. Jarvis hears one microphone, so this keeps the `moi` track only:

- segments of `moi` closer than `--merge-gap` seconds become one utterance,
  so the pauses inside a sentence stay as they were said;
- each utterance is cut with `--pad` seconds around it and the utterances
  are laid end to end with `--gap` seconds of silence between them, longer
  than any end-of-utterance silence the bench tries;
- each source gives at most `--max-speech` seconds of speech.

Writes `<out>/<name>.wav` per source (16 kHz mono 16-bit) and
`<out>/reference.jsonl` in the format of `jarvis-bench`. The audio is not
committed: it stays where `--out` points.

    compact.py --out DIR [--merge-gap S] [--gap S] [--pad S] [--max-speech S] NAME=SOURCE_DIR...

Standard library only.
"""

import argparse
import json
import sys
import wave
from pathlib import Path

RATE = 16_000


def read_track(path: Path) -> bytes:
    with wave.open(str(path), "rb") as w:
        if (w.getframerate(), w.getnchannels(), w.getsampwidth()) != (RATE, 1, 2):
            sys.exit(f"{path}: expected 16 kHz mono 16-bit")
        return w.readframes(w.getnframes())


def utterances(reference: Path, merge_gap: float):
    """`moi` segments merged when closer than `merge_gap`."""
    merged = []
    for line in reference.read_text(encoding="utf-8").splitlines():
        seg = json.loads(line)
        if seg.get("source") != "moi" or not seg["text"].strip():
            continue
        if merged and seg["lang"] == merged[-1]["lang"] and seg["start"] - merged[-1]["end"] < merge_gap:
            merged[-1]["end"] = max(merged[-1]["end"], seg["end"])
            merged[-1]["text"] += " " + seg["text"].strip()
        else:
            merged.append(
                {"start": seg["start"], "end": seg["end"], "lang": seg["lang"], "text": seg["text"].strip()}
            )
    return merged


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--merge-gap", type=float, default=1.0)
    parser.add_argument("--gap", type=float, default=2.5)
    parser.add_argument("--pad", type=float, default=0.15)
    parser.add_argument("--max-speech", type=float, default=150.0)
    parser.add_argument("sources", nargs="+", metavar="NAME=SOURCE_DIR")
    args = parser.parse_args()
    names = [spec.partition("=")[0] for spec in args.sources]
    if len(set(names)) != len(names):
        parser.error("each NAME must be given once")
    args.out.mkdir(parents=True, exist_ok=True)

    lines = []
    for spec in args.sources:
        name, _, source = spec.partition("=")
        source = Path(source).expanduser()
        audio = read_track(source / "moi.wav")
        total = len(audio) // 2
        out = bytearray(b"\0\0" * int(0.5 * RATE))
        speech = 0.0
        for utt in utterances(source / "reference.jsonl", args.merge_gap):
            if utt["lang"] not in ("fr", "en"):
                continue
            lo = max(0, int((utt["start"] - args.pad) * RATE))
            hi = min(total, int((utt["end"] + args.pad) * RATE))
            start = len(out) // 2 / RATE + (utt["start"] - lo / RATE)
            out += audio[2 * lo : 2 * hi]
            end = start + (utt["end"] - utt["start"])
            lines.append(
                {"audio": f"{name}.wav", "start": round(start, 3), "end": round(end, 3),
                 "lang": utt["lang"], "text": utt["text"]}
            )
            out += b"\0\0" * int(args.gap * RATE)
            speech += utt["end"] - utt["start"]
            if speech >= args.max_speech:
                break
        with wave.open(str(args.out / f"{name}.wav"), "wb") as w:
            w.setnchannels(1)
            w.setsampwidth(2)
            w.setframerate(RATE)
            w.writeframes(bytes(out))
        print(f"{name}: {speech:.0f} s of speech, {len(out) / 2 / RATE:.0f} s of audio", file=sys.stderr)

    with open(args.out / "reference.jsonl", "w", encoding="utf-8") as f:
        for line in lines:
            f.write(json.dumps(line, ensure_ascii=False) + "\n")


if __name__ == "__main__":
    main()
