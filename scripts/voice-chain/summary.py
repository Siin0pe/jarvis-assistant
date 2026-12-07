"""Tables of the voice chain recette, in Markdown (JAR-139).

    python summary.py <corpus.json> <offline scores> [<test log>]

Reads what `a_synthetic_corpus_goes_through_the_real_chain` wrote and the
output of `score.py` on the same clips, and prints per language: the wake
rate through the chain and offline, the word error rate of the final texts,
the delays from the end of speech, and what « stop » did. With the test's
log, also the microphone audio the listening thread dropped.
"""

import json
import re
import statistics
import sys
from pathlib import Path

THRESHOLD = 0.5


def quantiles(values):
    if not values:
        return "—"
    values = sorted(values)
    p90 = values[min(len(values) - 1, round(0.9 * (len(values) - 1)))]
    return f"{statistics.median(values):.2f} / {p90:.2f}"


def main(corpus, scores, log):
    requests = json.loads(corpus.read_text())["requests"]
    offline = dict(line.split() for line in scores.read_text().splitlines() if line.strip())
    print("| Language | Requests | Woke (chain) | Woke offline (≥ 0.5) | WER of the woken | Final text, s | First sound, s | « stop » cut | Cut after « stop », s |")
    print("| -- | --: | --: | --: | --: | --: | --: | --: | --: |")
    for lang in ("fr", "en"):
        rows = [r for r in requests if r["lang"] == lang]
        if not rows:
            continue
        woke = [r for r in rows if r["woke"]]
        above = [r for r in rows if float(offline.get(r["file"], 0)) >= THRESHOLD]
        heard = [r for r in woke if r.get("referenceWords")]
        errors = sum(r["wordErrors"] for r in heard)
        words = sum(r["referenceWords"] for r in heard)
        wer = f"{100 * errors / words:.1f} % ({errors}/{words})" if words else "—"
        finals = [r["finalSeconds"] for r in woke if r.get("finalSeconds") is not None]
        sounds = [r["firstSoundSeconds"] for r in woke if r.get("firstSoundSeconds") is not None]
        stops = [r["stop"] for r in woke if r.get("stop")]
        cuts = [s["cutSeconds"] for s in stops if s.get("cutSeconds") is not None]
        print(
            f"| {lang} | {len(rows)} | {len(woke)} | {len(above)} | {wer} | {quantiles(finals)} | "
            f"{quantiles(sounds)} | {len(cuts)} of {len(stops)} | {quantiles(cuts)} |"
        )
    print()
    print("| Clip | Offline score | Woke | Transcript | Word errors | « stop » |")
    print("| -- | --: | -- | -- | --: | -- |")
    for r in requests:
        stop = r.get("stop") or {}
        stop_text = "cut" if stop.get("cutSeconds") is not None else ("misheard: " + stop["misheardAs"] if stop.get("misheardAs") else "—")
        print(
            f"| {r['file']} | {offline.get(r['file'], '?')} | {'yes' if r['woke'] else 'no'} | "
            f"{r.get('transcript') or ''} | {r.get('wordErrors', '')} | {stop_text if r['woke'] else ''} |"
        )
    if log:
        dropped = [int(n) for n in re.findall(r"fell behind dropped=(\d+)", re.sub(r"\x1b\[[0-9;]*m", "", log.read_text()))]
        print()
        print(f"Microphone audio dropped: {len(dropped)} times, {sum(dropped) / 16_000:.1f} s in all, {max(dropped, default=0) / 16_000:.2f} s at most.")


if __name__ == "__main__":
    main(Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3]) if len(sys.argv) > 3 else None)
