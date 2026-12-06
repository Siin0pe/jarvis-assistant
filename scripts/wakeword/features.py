"""openWakeWord features of the clips, and their CPU cost (JAR-89, for JAR-90).

openWakeWord's chain: 16 kHz audio → `melspectrogram.onnx` (32 bands, a frame
every 10 ms, then x/10 + 2) → `embedding_model.onnx` (windows of 76 frames
every 8, one vector of 96 values every 80 ms) → the wake word model, which
reads the last 16 vectors. Only that last model is trained (JAR-90); the two
first come from openWakeWord v0.5.1, as `models.lock` pins them.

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

from augment import Backgrounds, augment
from common import MODELS, SAMPLE_RATE, DataError, check_room, read_wav, sha256_file

OWW_MODELS = {
    "melspectrogram.onnx": "ba2b0e0f8b7b875369a2c89cb13360ff53bac436f2895cced9f479fa65eb176f",
    "embedding_model.onnx": "70d164290c1d095d1d4ee149bc5e00543250a7316b59f31d056cff7bd3075c1f",
}
"""SHA-256 of openWakeWord v0.5.1's feature models, as in `models.lock` (`openwakeword-hey-jarvis`)."""

WINDOW_SAMPLES = 32_000
"""2 s: openWakeWord's `total_length` for a clip of about 1.25 s or less (median + 750 ms, 2 s at least),
which gives exactly 16 vectors."""
FRAMES, EMB = 16, 96
BACKGROUND_STEP = SAMPLE_RATE // 2
"""Background windows every 0.5 s: two windows 80 ms apart share 15 vectors of 16, so a denser step
adds disk and little else."""


class OwwFeatures:
    """Mel spectrogram then embeddings, as openWakeWord's `AudioFeatures` computes them."""

    def __init__(self, threads: int, models: Path = MODELS / "openwakeword-hey-jarvis"):
        import onnxruntime as ort

        for name, sha in OWW_MODELS.items():
            path = models / name
            if not path.is_file() or sha256_file(path) != sha:
                raise DataError(f"{path}: missing or not openWakeWord v0.5.1 (install `openwakeword-hey-jarvis`)")
        opts = ort.SessionOptions()
        opts.intra_op_num_threads = threads
        opts.inter_op_num_threads = 1
        cpu = ["CPUExecutionProvider"]
        self.mel = ort.InferenceSession(str(models / "melspectrogram.onnx"), opts, providers=cpu)
        self.emb = ort.InferenceSession(str(models / "embedding_model.onnx"), opts, providers=cpu)

    def embeddings(self, audio: np.ndarray) -> np.ndarray:
        """Vectors (n, 96) of a float clip in [-1, 1]; openWakeWord reads int16-scaled samples."""
        x = (audio * 32767).astype(np.float32)[None, :]
        spec = np.squeeze(self.mel.run(None, {"input": x})[0]) / 10 + 2
        n = (spec.shape[0] - 76) // 8 + 1
        if n <= 0:
            return np.zeros((0, EMB), np.float32)
        windows = np.stack([spec[8 * j : 8 * j + 76] for j in range(n)])[:, :, :, None].astype(np.float32)
        return np.concatenate(
            [self.emb.run(None, {"input_1": windows[b : b + 256]})[0] for b in range(0, n, 256)]
        ).reshape(-1, EMB)


def recording(path: Path) -> str:
    """What must not straddle training and validation: the LibriSpeech speaker, a FLEURS utterance
    (FLEURS names no speaker), the whole recording of any other source."""
    source = path.parent.name
    if source.startswith("mini-librispeech"):
        return f"{source}/{path.stem.split('-')[0]}"
    if source.startswith("fleurs"):
        return f"{source}/{path.stem.rsplit('-', 1)[0]}"
    return source


def held_out(path: Path) -> bool:
    """About one recording (or speaker) in ten, by a hash of its key, is kept for validation."""
    return hashlib.sha256(recording(path).encode()).digest()[0] < 26


def clip_features(
    rows: list[dict], clips: Path, feats: OwwFeatures, backgrounds: Backgrounds, rounds: int, seed: int
) -> tuple[np.ndarray, float, float]:
    """Augmented windows of the clips, `rounds` per clip: (features, augmentation CPU s, feature CPU s)."""
    out = np.zeros((len(rows) * rounds, FRAMES, EMB), np.float32)
    t_aug = t_feat = 0.0
    k = 0
    for r in range(rounds):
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
        step = BACKGROUND_STEP // 1280  # vectors every 80 ms
        for j in range(0, len(emb) - FRAMES + 1, step):
            windows.append(emb[j : j + FRAMES])
    train = np.stack(windows).astype(np.float16) if windows else np.zeros((0, FRAMES, EMB), np.float16)
    validation = np.concatenate(stream) if stream else np.zeros((0, EMB), np.float32)
    return train, validation, seconds, cpu


def run(data: Path, threads: int, rounds: int, limit: int | None, seed: int, with_background: bool) -> dict:
    """Computes every feature file; `limit` keeps the first clips of each set (a trial)."""
    clips = data / "clips"
    meta = clips / "metadata.jsonl"
    if not meta.is_file():
        raise DataError(f"{meta} is missing: run `generate` first")
    rows = [json.loads(line) for line in meta.read_text(encoding="utf-8").splitlines()]
    bg_files = sorted((data / "background").glob("*/*.wav"))
    backgrounds = Backgrounds([f for f in bg_files if not held_out(f)])
    feats = OwwFeatures(threads)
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
