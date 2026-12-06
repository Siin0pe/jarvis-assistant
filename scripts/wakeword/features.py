"""openWakeWord features of the clips, and their CPU cost (JAR-89, for JAR-90).

openWakeWord's chain: 16 kHz audio → `melspectrogram.onnx` (32 bands, a frame
every 10 ms, then x/10 + 2) → `embedding_model.onnx` (windows of 76 frames
every 8, one vector of 96 values every 80 ms) → the wake word model, which
reads the last 16 vectors. Only that last model is trained (JAR-90); the two
first are Jarvis's own build of openWakeWord v0.5.1's (`feature_models.py`).

Outputs, under `<data>/features/`, in the shapes openWakeWord's `train.py`
reads:

- `positive_{train,test}.npy` and `negative_{train,test}.npy` (the words close
  to « Jarvis »): (clips, 16, 96) float32, one augmented window per clip and
  round;
- `background_train.npy`: (windows, 16, 96) float16, windows of the downloaded
  negatives every 0.5 s (a stand-in for ACAV100M, which is non-commercial);
- `background_validation.npy`: (vectors, 96) float32, the held-out
  background files as one stream, for false wakes per hour;
- `timing.json`: CPU seconds per clip for augmentation and for features.
"""

from __future__ import annotations

import hashlib
import json
import time
from pathlib import Path

import numpy as np
from numpy.lib.stride_tricks import sliding_window_view

from augment import Backgrounds, augment
from common import MODELS, SAMPLE_RATE, DataError, check_room, read_jsonl, read_wav, sha256_file
from feature_models import FEATURE_MODELS
from sources import speaker

FEATURES_ID = "jarvis-wakeword-features"
"""`models.lock` entry of the two feature models Jarvis builds (`feature_models.py`, ADR-0037): equal to
openWakeWord v0.5.1's on the same input, from Apache-2.0 and BSD-2-Clause sources only."""

WINDOW_SAMPLES = 32_000
"""2 s: openWakeWord's `total_length` for a clip of about 1.25 s or less (median + 750 ms, 2 s at least),
which gives exactly 16 vectors."""
FRAMES, EMB = 16, 96
STREAM_CHUNK, STREAM_MEL_SAMPLES = 1280, 1760
"""openWakeWord's live chunk (80 ms) and the samples its mel reads for it (the chunk and 3 hops more)."""
BACKGROUND_STEP = 6
"""Background windows every 6 vectors (0.48 s): two windows 80 ms apart share 15 vectors of 16, so a denser step
adds disk and little else."""


class OwwFeatures:
    """Mel spectrogram then embeddings, as openWakeWord's `AudioFeatures` computes them."""

    def __init__(self, threads: int, models: Path = MODELS / FEATURES_ID, provider: str = "cpu"):
        from gpu import ONNXRUNTIME, check_session, prepare

        prepare(provider)
        import onnxruntime as ort

        for name, sha in FEATURE_MODELS.items():
            path = models / name
            if not path.is_file() or sha256_file(path) != sha:
                raise DataError(f"{path}: missing or not the pinned build (run `wakeword.py feature-models`)")
        opts = ort.SessionOptions()
        opts.intra_op_num_threads = threads
        opts.inter_op_num_threads = 1
        providers = [ONNXRUNTIME[provider]]
        self.mel = ort.InferenceSession(str(models / "melspectrogram.onnx"), opts, providers=providers)
        self.emb = ort.InferenceSession(str(models / "embedding_model.onnx"), opts, providers=providers)
        check_session(self.mel, provider, "melspectrogram.onnx")
        check_session(self.emb, provider, "embedding_model.onnx")

    def embeddings(self, audio: np.ndarray) -> np.ndarray:
        """Vectors (n, 96) of a float clip in [-1, 1]; openWakeWord reads int16-scaled samples."""
        x = (audio * 32767).astype(np.float32)[None, :]
        spec = np.squeeze(self.mel.run(None, {"input": x})[0]) / 10 + 2
        n = (spec.shape[0] - 76) // 8 + 1
        if n <= 0:
            return np.zeros((0, EMB), np.float32)
        windows = sliding_window_view(spec, 76, axis=0)[::8].transpose(0, 2, 1)[:, :, :, None].astype(np.float32)
        return self._embed(windows)

    def _embed(self, windows: np.ndarray) -> np.ndarray:
        n = len(windows)
        return np.concatenate(
            [self.emb.run(None, {"input_1": windows[b : b + 256]})[0] for b in range(0, n, 256)]
        ).reshape(-1, EMB)

    def streaming_embeddings(self, audio: np.ndarray) -> np.ndarray:
        """Vectors (n, 96) as openWakeWord computes them live, and Jarvis after it: the mel of the last
        1,760 samples every 1,280 (one call each, so each has its own 80 dB floor), 8 frames a call,
        appended to a buffer that starts as 76 frames of ones; one vector per call from its last 76 frames."""
        lead = STREAM_MEL_SAMPLES - STREAM_CHUNK
        x = np.concatenate([np.zeros(lead, np.float32), (audio * 32767).astype(np.float32)])
        n = (len(x) - lead) // STREAM_CHUNK
        if n == 0:
            return np.zeros((0, EMB), np.float32)
        frames = [np.ones((76, 32), np.float32)]
        for k in range(n):  # one call per chunk: batching them would share one 80 dB floor
            piece = x[None, k * STREAM_CHUNK : k * STREAM_CHUNK + STREAM_MEL_SAMPLES]
            frames.append(np.squeeze(self.mel.run(None, {"input": piece})[0]) / 10 + 2)
        spec = np.concatenate(frames).astype(np.float32, copy=False)
        windows = sliding_window_view(spec, 76, axis=0)[8::8].transpose(0, 2, 1)[:, :, :, None]
        return self._embed(np.ascontiguousarray(windows))


def held_out(path: Path) -> bool:
    """About one speaker (or recording) in ten, by a hash of `sources.speaker`, is kept for validation:
    none straddles training and validation."""
    return hashlib.sha256(speaker(path.parent.name, path.stem).encode()).digest()[0] < 26


def clip_features(
    rows: list[dict],
    clips: Path,
    feats: OwwFeatures,
    backgrounds: Backgrounds,
    rounds: int,
    seed: int,
    first_round: int = 0,
) -> tuple[np.ndarray, float, float]:
    """Augmented windows of the clips, `rounds` per clip: (features, augmentation CPU s, feature CPU s).

    Round `r` of a clip always draws the same augmentation; `first_round` starts after rounds already
    computed, so added rounds never repeat them."""
    out = np.zeros((len(rows) * rounds, FRAMES, EMB), np.float32)
    t_aug = t_feat = 0.0
    k = 0
    for r in range(first_round, first_round + rounds):
        for row in rows:
            rng = np.random.default_rng([seed, r, int(hashlib.sha256(row["id"].encode()).hexdigest()[:8], 16)])
            t0 = time.process_time()
            window = augment(read_wav(clips / row["file"]), WINDOW_SAMPLES, rng, backgrounds)
            t1 = time.process_time()
            emb = feats.embeddings(window)
            t_feat += time.process_time() - t1
            t_aug += t1 - t0
            if len(emb) != FRAMES:
                raise DataError(f"{row['file']}: {len(emb)} vectors, expected {FRAMES}")
            out[k] = emb
            k += 1
    return out, t_aug, t_feat


def background_features(files: list[Path], feats: OwwFeatures) -> tuple[np.ndarray, np.ndarray, float, float]:
    """Training windows of the training files, and the validation stream of the held-out ones."""
    windows, stream = [], []
    seconds = cpu = 0.0
    for path in files:
        audio = read_wav(path)
        t0 = time.process_time()
        emb = feats.embeddings(audio)
        cpu += time.process_time() - t0
        seconds += len(audio) / SAMPLE_RATE
        if held_out(path):
            stream.append(emb)
            continue
        if len(emb) >= FRAMES:
            windows.append(sliding_window_view(emb, FRAMES, axis=0)[::BACKGROUND_STEP].transpose(0, 2, 1))
    train = np.concatenate(windows).astype(np.float16) if windows else np.zeros((0, FRAMES, EMB), np.float16)
    validation = np.concatenate(stream) if stream else np.zeros((0, EMB), np.float32)
    return train, validation, seconds, cpu


def run(
    data: Path, threads: int, rounds: int, limit: int | None, seed: int, with_background: bool, provider: str = "cpu"
) -> dict:
    """Computes every feature file; `limit` keeps the first clips of each set (a trial)."""
    clips = data / "clips"
    meta = clips / "metadata.jsonl"
    if not meta.is_file():
        raise DataError(f"{meta} is missing: run `generate` first")
    rows = read_jsonl(meta)
    bg_files = sorted((data / "background").glob("*/*.wav"))
    backgrounds = Backgrounds([f for f in bg_files if not held_out(f)])
    feats = OwwFeatures(threads, provider=provider)
    out = data / "features"
    out.mkdir(parents=True, exist_ok=True)
    timing: dict = {"threads": threads, "rounds": rounds, "window_seconds": WINDOW_SAMPLES / SAMPLE_RATE, "sets": {}}
    for label in ("positive", "negative"):
        for split in ("train", "test"):
            subset = sorted((r for r in rows if r["label"] == label and r["split"] == split), key=lambda r: r["id"])
            if limit is not None:
                subset = subset[:limit]
            if not subset:
                continue
            check_room(len(subset) * rounds * FRAMES * EMB * 4, data)
            t0 = time.time()
            x, t_aug, t_feat = clip_features(subset, clips, feats, backgrounds, rounds, seed)
            np.save(out / f"{label}_{split}.npy", x)
            n = len(x)
            timing["sets"][f"{label}_{split}"] = {
                "windows": n,
                "wall_seconds": round(time.time() - t0, 1),
                "augment_cpu_ms_per_clip": round(1000 * t_aug / n, 2),
                "features_cpu_ms_per_clip": round(1000 * t_feat / n, 2),
            }
            print(f"  {label}_{split}: {n} windows, {timing['sets'][f'{label}_{split}']}", flush=True)
    if with_background and bg_files:
        files = bg_files if limit is None else bg_files[:limit]
        train, validation, seconds, cpu = background_features(files, feats)
        check_room(train.nbytes + validation.nbytes, data)
        np.save(out / "background_train.npy", train)
        np.save(out / "background_validation.npy", validation)
        timing["background"] = {
            "audio_hours": round(seconds / 3600, 3),
            "train_windows": len(train),
            "validation_hours": round(len(validation) * 0.08 / 3600, 3),
            "features_cpu_seconds_per_audio_hour": round(cpu / max(seconds, 1e-9) * 3600, 1),
        }
        print(f"  background: {timing['background']}", flush=True)
    (out / "timing.json").write_text(json.dumps(timing, indent=2) + "\n", encoding="utf-8")
    return timing


_WORKER: tuple | None = None


def _init_rounds(data: str, threads: int) -> None:
    global _WORKER
    files = sorted((Path(data) / "background").glob("*/*.wav"))
    _WORKER = (Path(data) / "clips", OwwFeatures(threads), Backgrounds([f for f in files if not held_out(f)]))


def _rounds_of(job: tuple[list[dict], int, int, int]) -> np.ndarray:
    rows, rounds, seed, first = job
    clips, feats, backgrounds = _WORKER
    return clip_features(rows, clips, feats, backgrounds, rounds, seed, first)[0]


def rounds_done(features: Path, default: int = 1) -> int:
    """The augmentation rounds the training files already hold, from `timing.json` (`features --rounds`),
    so added rounds start after them and never repeat one."""
    timing = features / "timing.json"
    if not timing.is_file():
        return default
    return int(json.loads(timing.read_text(encoding="utf-8")).get("rounds", default))


def add_rounds(data: Path, rounds: int, jobs: int, seed: int, first_round: int = 1) -> dict:
    """Adds `rounds` augmented windows per training clip to `positive_train.npy` and
    `negative_train.npy`, in `jobs` processes.

    openWakeWord's `custom_model.yml` asks for 20,000 positive clips at least, « often 100,000+ is
    best »; the tower made 12,000 with one round each (9,620 training windows). New rounds draw other
    placements, rooms, noises and gains of the same clips, after the rounds the files already hold.
    """
    from multiprocessing import get_context

    rows = read_jsonl(data / "clips" / "metadata.jsonl")
    out = data / "features"
    if not rows or not any((data / "background").glob("*/*.wav")):
        raise DataError(
            f"{data}: no clips or background audio: --synthetic-rounds needs the synthetic zip, not the features one"
        )
    missing = [r["file"] for r in rows[:20] if not (data / "clips" / r["file"]).is_file()]
    if missing:
        raise DataError(f"{data / 'clips'}: {missing[0]} is missing: --synthetic-rounds needs the clips' audio")
    first_round = rounds_done(out, first_round)
    report = {"first_round": first_round}
    with get_context("spawn").Pool(jobs, initializer=_init_rounds, initargs=(str(data), 1)) as pool:
        for label in ("positive", "negative"):
            subset = sorted((r for r in rows if r["label"] == label and r["split"] == "train"), key=lambda r: r["id"])
            if not subset:
                continue
            chunks = [(subset[k::jobs], rounds, seed, first_round) for k in range(jobs)]
            added = np.concatenate(pool.map(_rounds_of, chunks))
            path = out / f"{label}_train.npy"
            check_room(added.nbytes, data)
            x = np.concatenate([np.load(path), added])
            tmp = out / f"{label}_train.tmp.npy"
            np.save(tmp, x)
            tmp.replace(path)
            report[label] = {"clips": len(subset), "windows": len(x)}
            print(f"  {label}_train: {len(x)} windows", flush=True)
    return report
