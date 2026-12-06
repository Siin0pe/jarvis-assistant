"""Plans and renders the synthetic clips: « Jarvis » and the words close to it (JAR-89).

Each clip draws a voice, a language the voice speaks, a text, a speed (given
to the engine) and a pitch (a resampling, which also changes the length: a
pseudo-speaker). One synthesis gives `pitches` clips at different pitches.

The plan is drawn clip by clip from a generator seeded by the clip's own
index, so asking for more clips later keeps the first ones: a dataset grows
without being redrawn. A clip whose file exists is not rendered again.

Held-out voices (`Voice.test`) and one clip in ten of the single-speaker
voices go to the `test` split, to measure detection on unheard voices.
"""

from __future__ import annotations

import json
import multiprocessing
import random
import statistics
import time
from dataclasses import asdict, dataclass
from fractions import Fraction
from pathlib import Path

import numpy as np

from common import SAMPLE_RATE, DataError, check_room, read_jsonl, write_wav
from voices import ENGINE_WEIGHT, NEAR, POSITIVES, Engines, Voice

SPEEDS = (0.8, 0.9, 1.0, 1.1, 1.25)
"""Engine speed factors: > 1 speaks faster."""
PITCHES = (0.88, 0.92, 0.96, 1.0, 1.04, 1.08, 1.12)
"""Pitch factors, about -2.2 to +2 semitones; openWakeWord's training adds up to ±3 semitones."""
LEAD_SECONDS = 0.05
MIN_SECONDS = 0.25
MAX_SECONDS = 3.0
"""A clip outside 0.25 to 3 s is a failed synthesis: dropped."""
SHORT_RATIO, LONG_RATIO = 0.6, 2.5
"""A clip whose length per letter, brought back to speed and pitch 1, is under 0.6 or over 2.5 times
the median of its engine and language is dropped: Pocket TTS sometimes stops early (« Hey, Jarvis! »
in 0.5 s, heard « Just »), and a voice may trail or babble (Kobi's 2.5 bound)."""
SILENCE_DB = -40.0
"""Leading and trailing audio 40 dB under the clip's peak is trimmed."""


@dataclass
class Clip:
    """One planned clip."""

    id: str
    label: str  # positive | negative
    kind: str  # wake | near
    split: str
    lang: str
    text: str
    voice: str
    engine: str
    speed: float
    pitch: float
    synthesis: str  # clips of one synthesis share it


def pick_voice(voices: list[Voice], rng: random.Random) -> Voice:
    """A voice drawn so that each engine gets its ENGINE_WEIGHT share, whatever its number of speakers."""
    engines = sorted({v.engine for v in voices})
    engine = rng.choices(engines, weights=[ENGINE_WEIGHT[e] for e in engines])[0]
    return rng.choice([v for v in voices if v.engine == engine])


def plan(voices: list[Voice], label: str, syntheses: int, pitches: int, seed: str) -> list[Clip]:
    """The clips of `syntheses` syntheses; the same seed and index always give the same clip."""
    texts = POSITIVES if label == "positive" else NEAR
    clips = []
    for n in range(syntheses):
        rng = random.Random(f"{seed}/{label}/{n}")
        voice = pick_voice(voices, rng)
        lang = rng.choice(voice.langs)
        text = rng.choice([t for t in texts[lang] if len(t.split()) >= voice.min_words])
        speed = rng.choice(SPEEDS)
        held = voice.test or (voice.test_fraction > 0 and rng.random() < voice.test_fraction)
        for k, pitch in enumerate(rng.sample(PITCHES, pitches)):
            clips.append(
                Clip(
                    id=f"{label}-{n:06d}-{k}",
                    label=label,
                    kind="wake" if label == "positive" else "near",
                    split="test" if held else "train",
                    lang=lang,
                    text=text,
                    voice=voice.name,
                    engine=voice.engine,
                    speed=speed,
                    pitch=pitch,
                    synthesis=f"{label}-{n:06d}",
                )
            )
    return clips


def trim(x: np.ndarray) -> np.ndarray:
    """Cuts the silence before and after the speech, keeping LEAD_SECONDS on each side."""
    frame = SAMPLE_RATE // 100
    n = len(x) // frame
    if n == 0:
        return x
    rms = np.sqrt(np.mean(x[: n * frame].reshape(n, frame) ** 2, axis=1)) + 1e-12
    loud = np.nonzero(20 * np.log10(rms / rms.max()) > SILENCE_DB)[0]
    lead = int(LEAD_SECONDS * SAMPLE_RATE)
    start = max(0, loud[0] * frame - lead)
    end = min(len(x), (loud[-1] + 1) * frame + lead)
    return x[start:end]


def shift_pitch(x: np.ndarray, factor: float) -> np.ndarray:
    """Raises the pitch by `factor` (and shortens the clip by as much): resampled, played at the same rate."""
    if factor == 1.0:
        return x
    from scipy.signal import resample_poly

    ratio = Fraction(factor).limit_denominator(50)
    return resample_poly(x, ratio.denominator, ratio.numerator).astype(np.float32)


def level(x: np.ndarray, rng: random.Random) -> np.ndarray:
    """Peak between -12 and -1 dBFS: augmentation sets the final gain."""
    peak = float(np.abs(x).max()) + 1e-9
    return x / peak * 10 ** (rng.uniform(-12, -1) / 20)


_engines: Engines | None = None
_voices: dict[str, Voice] = {}


def _init(threads: int, voices: list[Voice], provider: str = "cpu") -> None:
    global _engines, _voices
    if provider == "cuda":
        from gpu import preload

        preload()  # before sherpa-onnx loads its CUDA provider
    _engines = Engines(threads, provider=provider)
    _voices = {v.name: v for v in voices}


def dropped_row(clip_id: str, voice: str, text: str, reason: str) -> dict:
    """The record of a clip left out, in `dropped.jsonl`."""
    return {"id": clip_id, "voice": voice, "text": text, "dropped": reason}


def _render(args: tuple[Path, list[Clip]]) -> list[dict]:
    """Synthesizes one clip group (one synthesis), writes its WAV files, returns their metadata."""
    out, group = args
    first = group[0]
    if _engines is None:
        raise DataError("worker not initialized")
    t0 = time.process_time()
    try:
        speech = trim(_engines.say(_voices[first.voice], first.text, first.lang, first.speed))
    except DataError:
        raise  # a missing model or reference stops the run
    except Exception as error:  # noqa: BLE001  a voice failing on one text is recorded, not fatal
        return [dropped_row(c.id, c.voice, c.text, f"synthesis failed: {error}") for c in group]
    cpu = time.process_time() - t0
    rows = []
    for c in group:
        x = shift_pitch(speech, c.pitch)
        seconds = len(x) / SAMPLE_RATE
        if not MIN_SECONDS <= seconds <= MAX_SECONDS:
            rows.append(dropped_row(c.id, c.voice, c.text, f"{seconds:.2f} s"))
            continue
        path = out / c.label / c.split / f"{c.id}.wav"
        write_wav(path, level(x, random.Random(c.id)))
        rows.append(
            {
                **asdict(c),
                "license": _voices[c.voice].license,
                "file": str(path.relative_to(out)),
                "seconds": round(seconds, 3),
                "cpu_seconds": round(cpu / len(group), 3),
            }
        )
    return rows


PENDING = "pending.jsonl"
"""Rows written as each synthesis ends, so an interrupted run loses none: the next run merges them."""


def known_ids(out: Path) -> set[str]:
    """Ids already kept, dropped, or rendered by an interrupted run: never rendered again."""
    return {row["id"] for name in ("metadata.jsonl", "dropped.jsonl", PENDING) for row in read_jsonl(out / name)}


def render(
    out: Path, data: Path, clips: list[Clip], voices: list[Voice], jobs: int, threads: int, provider: str = "cpu"
) -> None:
    """Renders the clips not yet known with `jobs` processes of `threads` threads on `provider`, into PENDING."""
    known = known_ids(out)
    todo: dict[str, list[Clip]] = {}
    for c in clips:
        if c.id not in known:
            todo.setdefault(c.synthesis, []).append(c)
    # A clip of 3 s at most is 96 kB: check the room for all of them before starting.
    check_room(96_000 * sum(len(g) for g in todo.values()), data)
    groups = sorted(todo.values(), key=lambda g: (g[0].engine, g[0].voice))
    out.mkdir(parents=True, exist_ok=True)
    t0 = time.time()
    with (
        multiprocessing.get_context("spawn").Pool(jobs, _init, (threads, voices, provider)) as pool,
        (out / PENDING).open("a", encoding="utf-8") as pending,
    ):
        for i, result in enumerate(pool.imap_unordered(_render, [(out, g) for g in groups], chunksize=4)):
            for row in result:
                pending.write(json.dumps(row, ensure_ascii=False) + "\n")
            pending.flush()
            if (i + 1) % 100 == 0 or i + 1 == len(groups):
                print(f"  {i + 1}/{len(groups)} syntheses, {time.time() - t0:.0f} s", flush=True)


def letters(text: str) -> int:
    return sum(ch.isalpha() for ch in text)


def outliers(rows: list[dict], new: set[str] | None = None) -> set[str]:
    """Ids of the clips far too short or too long for their text (SHORT_RATIO, LONG_RATIO).

    Medians come from every row; only the ids in `new` (all when None) can be dropped, so a clip
    kept by an earlier run stays when the medians move."""
    pace = {r["id"]: r["seconds"] * r["speed"] * r["pitch"] / max(letters(r["text"]), 1) for r in rows}
    medians = {}
    for key in {(r["engine"], r["lang"]) for r in rows}:
        medians[key] = statistics.median_high(pace[r["id"]] for r in rows if (r["engine"], r["lang"]) == key)
    return {
        r["id"]
        for r in rows
        if (new is None or r["id"] in new)
        and not SHORT_RATIO <= pace[r["id"]] / medians[(r["engine"], r["lang"])] <= LONG_RATIO
    }


def merge_metadata(out: Path) -> list[dict]:
    """Moves PENDING's rows to `metadata.jsonl` (one per kept clip) or `dropped.jsonl`."""
    meta, dropped, pending = out / "metadata.jsonl", out / "dropped.jsonl", out / PENDING
    out.mkdir(parents=True, exist_ok=True)  # a first run on a fresh data folder has no clips folder yet
    kept = {row["id"]: row for row in read_jsonl(meta)}
    new_dropped, new = [], set()
    for row in read_jsonl(pending):
        if "dropped" in row:
            new_dropped.append(row)
        else:
            kept[row["id"]] = row
            new.add(row["id"])
    for clip_id in outliers(list(kept.values()), new):
        row = kept.pop(clip_id)
        (out / row["file"]).unlink(missing_ok=True)
        new_dropped.append(
            dropped_row(clip_id, row["voice"], row["text"], f"{row['seconds']:.2f} s, far from its engine's pace")
        )
    lines = [json.dumps(kept[k], ensure_ascii=False) for k in sorted(kept)]
    meta.write_text("\n".join(lines) + ("\n" if lines else ""), encoding="utf-8")
    if new_dropped:
        with dropped.open("a", encoding="utf-8") as f:
            for row in new_dropped:
                f.write(json.dumps(row, ensure_ascii=False) + "\n")
    pending.unlink(missing_ok=True)
    return list(kept.values())
