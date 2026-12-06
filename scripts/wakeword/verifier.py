"""The personal verifier and the judgment on the human's held-out takes (JAR-90).

5. **Verifier** (`train_verifier`): openWakeWord's custom verifier, a logistic regression on
   standardized windows, trained on the human's training takes against their other speech and the
   background. Where the main model scores 0.1 or more, its score replaces the main one.
6. **Judge** (`evaluate`): the held-out takes stream through the features as Jarvis computes them
   (`OwwFeatures.streaming_embeddings`); a take is a wake if one window reaches 0.5. Recall comes
   from the held-out « Jarvis » takes, close words accepted from the held-out `near` and `mention`,
   false wakes per hour from the room's hour; each with the main model alone and with the verifier.

The verifier holds the human's voice: it stays where it is trained and is never published.
"""

from __future__ import annotations

import json
import time
from collections import defaultdict
from pathlib import Path

import numpy as np

from common import DataError, read_jsonl, read_wav

VERIFIER_TRIGGER = 0.1
"""openWakeWord's `custom_verifier_threshold` default: where the main score reaches it, the verifier's
score replaces it."""
VERIFIER_STEPS, VERIFIER_LR, VERIFIER_DECAY = 2000, 1e-3, 1e-2
VERIFIER_BACKGROUND = 4
"""Background windows per positive window among the verifier's negatives."""


# --- the verifier ---------------------------------------------------------------------------------


def verifier_network(mean, std):
    import torch.nn as nn

    class Verifier(nn.Module):
        """Standardized window → logistic regression, as openWakeWord's `custom_verifier_model.py`."""

        def __init__(self):
            super().__init__()
            self.register_buffer("mean", mean)
            self.register_buffer("std", std)
            self.linear = nn.Linear(mean.numel(), 1)

        def forward(self, x):
            return self.linear((x.flatten(1) - self.mean) / self.std).sigmoid()

    return Verifier()


def train_verifier(data: Path, out: Path, steps: int = VERIFIER_STEPS, seed: int = 1, device: str = "cpu") -> dict:
    """Trains the verifier on the human's training windows and exports `out` (input (batch, 16, 96) → score)."""
    import torch

    from features import EMB, FRAMES
    from train import export_classifier, pick_device

    device = pick_device(device)
    f = data / "features"
    paths = [f / "personal_positive_train.npy", f / "personal_negative_train.npy", f / "background_train.npy"]
    for p in paths:
        if not p.is_file():
            raise DataError(f"{p} is missing: run `personal` (and `features` for the background) first")
    pos, neg, background = (np.load(p, mmap_mode="r") for p in paths)
    rng = np.random.default_rng(seed)
    pick = rng.choice(len(background), min(len(background), VERIFIER_BACKGROUND * len(pos)), replace=False)
    x = np.concatenate([pos, neg, background[np.sort(pick)]]).astype(np.float32).reshape(-1, FRAMES * EMB)
    y = np.concatenate([np.ones(len(pos)), np.zeros(len(neg) + len(pick))]).astype(np.float32)
    torch.manual_seed(seed)
    xt, yt = torch.from_numpy(x).to(device), torch.from_numpy(y).to(device)
    model = verifier_network(xt.mean(0), xt.std(0) + 1e-6).to(device)
    weight = torch.where(yt == 1, len(y) / (2 * len(pos)), len(y) / (2 * (len(y) - len(pos))))
    optimizer = torch.optim.Adam(model.parameters(), lr=VERIFIER_LR, weight_decay=VERIFIER_DECAY)
    t0 = time.process_time()
    for _ in range(steps):
        optimizer.zero_grad()
        loss = torch.nn.functional.binary_cross_entropy(model(xt.view(-1, FRAMES, EMB)).squeeze(1), yt, weight)
        loss.backward()
        optimizer.step()
    model.eval()
    with torch.no_grad():
        p = model(xt.view(-1, FRAMES, EMB)).squeeze(1).cpu().numpy()
    model.cpu()
    out.parent.mkdir(parents=True, exist_ok=True)
    export_classifier(model, out)
    report = {
        "windows": {"positive": len(pos), "negative": len(neg), "background": len(pick)},
        "train_positive_accepted": float((p[: len(pos)] >= 0.5).mean()),
        "train_negative_accepted": float((p[len(pos) :] >= 0.5).mean()),
        "cpu_seconds": round(time.process_time() - t0, 1),
        "device": device,
    }
    out.with_suffix(".json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    return report


# --- judging -------------------------------------------------------------------------------------


def combined(main: np.ndarray, verifier: np.ndarray | None) -> np.ndarray:
    """openWakeWord's two stages: where the main score reaches `VERIFIER_TRIGGER`, the verifier's replaces it."""
    return main if verifier is None else np.where(main >= VERIFIER_TRIGGER, verifier, main)


def accepted(main: np.ndarray, verifier: np.ndarray | None) -> bool:
    """A take wakes Jarvis when one of its windows reaches the threshold."""
    from train import THRESHOLD

    return bool((combined(main, verifier) >= THRESHOLD).any())


def wakes(main: np.ndarray, verifier: np.ndarray | None) -> list[int]:
    """The windows where Jarvis wakes in a stream, one per refractory time."""
    from train import wake_indices

    return wake_indices(combined(main, verifier))


def take_sweep(peaks: dict[str, list[float]], ambient: list[np.ndarray], hours: float) -> list[dict]:
    """`train.sweep` on the human's takes: a take wakes at a threshold its best window reaches; the
    room's files count their wakes one by one (a wake never straddles two files)."""
    from train import THRESHOLDS, activations, sweep

    rows = sweep(np.array(peaks["positive"]), np.array(peaks["negative"]), {})
    for row, t in zip(rows, THRESHOLDS, strict=True):
        n = sum(activations(a, t) for a in ambient)
        row["false_wakes_per_hour_room"] = round(n / hours, 2) if hours else None
    return rows


def evaluate(data: Path, threads: int, main_path: Path | None = None, verifier_path: Path | None = None) -> dict:
    """Recall, close words accepted and false wakes per hour on the held-out takes, both stages."""
    import onnxruntime as ort

    from features import OwwFeatures
    from train import FRAMES, VECTOR_SECONDS, stream_windows

    out = data / "personal"
    rows = [r for r in read_jsonl(out / "takes.jsonl") if r["kept"] and r.get("split") == "eval"]
    if not rows:
        raise DataError(f"{out / 'takes.jsonl'}: no held-out take: run `personal` first")
    cpu = ["CPUExecutionProvider"]
    main_path = main_path or data / "model" / "jarvis.onnx"
    verifier_path = verifier_path or data / "model" / "jarvis-verifier.onnx"
    if not main_path.is_file():
        raise DataError(f"{main_path} is missing: run `train` first")
    main = ort.InferenceSession(str(main_path), providers=cpu)
    verifier = ort.InferenceSession(str(verifier_path), providers=cpu) if verifier_path.is_file() else None
    feats = OwwFeatures(threads)

    def scores(path: Path) -> tuple[np.ndarray, np.ndarray | None]:
        w = np.ascontiguousarray(stream_windows(feats.streaming_embeddings(read_wav(path))), np.float32)
        if len(w) == 0:
            return np.zeros(0), None if verifier is None else np.zeros(0)
        m = main.run(None, {"input": w})[0].ravel()
        return m, None if verifier is None else verifier.run(None, {"input": w})[0].ravel()

    stages = ("main",) if verifier is None else ("main", "with_verifier")
    groups: dict[str, dict[str, list[bool]]] = defaultdict(lambda: defaultdict(list))
    hours, false_wakes = 0.0, {s: [] for s in stages}
    peaks: dict[str, dict[str, list[float]]] = {s: {"positive": [], "negative": []} for s in stages}
    ambient: dict[str, list[np.ndarray]] = {s: [] for s in stages}
    for r in rows:
        m, v = scores(out / r["eval_file"])
        for s in stages:
            c = combined(m, v if s == "with_verifier" else None)
            if r["label"] == "ambient":
                ambient[s].append(c)
            else:
                peaks[s][r["label"]].append(float(c.max(initial=0.0)))
        if r["label"] == "ambient":
            hours += (len(m) + FRAMES - 1) * VECTOR_SECONDS / 3600
            for s in stages:
                for i in wakes(m, v if s == "with_verifier" else None):
                    false_wakes[s].append(
                        {"file": Path(r["eval_file"]).name, "at_s": round((i + FRAMES) * VECTOR_SECONDS, 2)}
                    )
            continue
        key = f"{r['label']}/{r['section']}" + (f"/{r['condition']}" if r["section"] == "serie" else "")
        for s in stages:
            groups[key][s].append(accepted(m, v if s == "with_verifier" else None))
    report: dict = {"stages": list(stages), "takes": {}, "ambient_hours": round(hours, 3)}
    for key, by_stage in sorted(groups.items()):
        report["takes"][key] = {"takes": len(by_stage["main"])} | {
            s: round(float(np.mean(a)), 3) for s, a in by_stage.items()
        }
    for label in ("positive", "negative"):
        name = "recall" if label == "positive" else "close_words_accepted"
        for s in stages:
            hits = [x for k, g in groups.items() if k.startswith(label) for x in g[s]]
            report[f"{name}_{s}"] = round(float(np.mean(hits)), 3) if hits else None
    for s in stages:
        report[f"false_wakes_per_hour_{s}"] = round(len(false_wakes[s]) / hours, 2) if hours else None
        report[f"false_wakes_{s}"] = false_wakes[s]
    report["thresholds"] = {s: take_sweep(peaks[s], ambient[s], hours) for s in stages}
    (out / "evaluation.json").write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    return report
