"""Trains the « Jarvis » wake word classifier on CPU, the way openWakeWord does (JAR-90).

The model and the schedule follow openWakeWord's `train.py` (main branch read 2026-12-06, Apache-2.0)
with `examples/custom_model.yml`'s values: a DNN of 32 units (flatten, linear, layer norm, ReLU, one
block of the same, a linear output and a sigmoid) reads 16 embedding vectors (1.28 s); Adam; three
sequences of `steps`, `steps / 10` and `steps / 10` steps at a learning rate of 1e-4, 1e-5 and 1e-6
with warm-up, hold and cosine decay; the weight of negatives grows linearly up to
`max_negative_weight` (doubled for the next sequence while false wakes stay above the target); only
the examples the model still gets wrong count (negatives scored ≥ 0.001, positives < 0.999), and a
batch with fewer than 128 of them is carried over.

A speaker's own recordings, once prepared (`personal.py`), join every batch (`PERSONAL_BATCH`).

One difference in the loss: the negative weight multiplies the negatives' mean loss against the
positives' mean (`class_weights`), not each negative example. openWakeWord's per-example weight
made every model here score every window under 0.5 (recall 0) within a few hundred steps.

Differences, for want of data: the background batch comes from the downloaded speech and music
(`background_train.npy`) instead of ACAV100M, which is non-commercial; and instead of averaging the
best checkpoints, the one kept has the best recall among those under the false wake target (else
the fewest false wakes), judged on half the held-out positives and close words; the other half
measures the chosen model (`test` in the report). False wakes come from the one held-out background
stream, also used to choose: they are a selection metric.

False wakes are counted as activations: windows scored ≥ 0.5 on the held-out background stream,
merged when closer than `REFRACTORY_VECTORS` (1.28 s), per hour of that stream.
"""

from __future__ import annotations

import json
import time
from pathlib import Path

import numpy as np

from common import DataError, check_room
from features import EMB, FRAMES

LAYER = 32
BATCH = {"positive": 50, "negative": 50, "background": 1024}
"""Examples per class and step, as `custom_model.yml`'s `batch_n_per_class` (close words are its
`adversarial_negative`)."""
PERSONAL_BATCH = {"personal_positive": 10, "personal_negative": 10}
"""Added to each batch when a speaker's own recordings are prepared (`personal.py`): about 40 training takes
against 1,634 synthetic clips, so each real take is drawn about eight times as often as a synthetic one."""
LR = 1e-4
MAX_NEGATIVE_WEIGHT = 100
"""Top of the negatives' weight against the positives' (`class_weights`), reached at the end of the
first sequence. Measured on JAR-89's data, 1,500 steps on CPU (2026-12-06):

| Weight | Recall (held-out) | False wakes per hour |
|---|---|---|
| 30 | 0.63 | 39 |
| 100 | 0.51 | 19 |
| 300 or more | 0 (collapsed) | 0 |

openWakeWord's 1,500 is per example, in a loss of another form."""
TARGET_FALSE_WAKES_PER_HOUR = 0.2
THRESHOLD = 0.5
"""Proposed defaults from openWakeWord's `custom_model.yml` (`target_false_positives_per_hour`) and its
scoring threshold: not in the specification, listed in docs/rules/numbers.md as proposals."""
THRESHOLDS = (0.3, 0.5, 0.7, 0.8, 0.9, 0.95, 0.98, 0.99, 0.995, 0.999)
"""Thresholds the report measures recall and false wakes at. openWakeWord reports its models at 0.5 and
leaves the threshold to the user; Jarvis's `wakeThreshold` maps the user's sensitivity onto it
(`1 - wakeThreshold / 100`), so the report shows where each threshold puts recall and false wakes."""
FALSE_WAKE_TARGETS = (1.0, 0.2)
"""False wakes per hour the report finds a threshold for: §6.1's « fewer than one per hour », and
openWakeWord's `target_false_positives_per_hour`."""
REFRACTORY_VECTORS = 16
VECTOR_SECONDS = 0.08
VALIDATIONS = 20
"""Validation points per sequence; the first sequence checks only its last quarter, as openWakeWord."""


def network():
    import torch.nn as nn

    class Block(nn.Module):
        def __init__(self):
            super().__init__()
            self.fcn_layer = nn.Linear(LAYER, LAYER)
            self.layer_norm = nn.LayerNorm(LAYER)

        def forward(self, x):
            return self.layer_norm(self.fcn_layer(x)).relu()

    class Net(nn.Module):
        def __init__(self):
            super().__init__()
            self.flatten = nn.Flatten()
            self.layer1 = nn.Linear(FRAMES * EMB, LAYER)
            self.layernorm1 = nn.LayerNorm(LAYER)
            self.blocks = nn.ModuleList([Block()])
            self.last_layer = nn.Linear(LAYER, 1)

        def forward(self, x):
            x = self.layernorm1(self.layer1(self.flatten(x))).relu()
            for block in self.blocks:
                x = block(x)
            return self.last_layer(x).sigmoid()

    return Net()


def learning_rate(step: int, total: int, warmup: int, hold: int, target: float) -> float:
    """openWakeWord's `lr_warmup_cosine_decay`: linear warm-up, hold, then cosine decay to 0."""
    if step < warmup:
        return target * step / warmup
    if step <= warmup + hold:
        return target
    return 0.5 * target * (1 + np.cos(np.pi * (step - warmup - hold) / float(total - warmup - hold)))


def wake_indices(scores: np.ndarray, threshold: float = THRESHOLD, refractory: int = REFRACTORY_VECTORS) -> list[int]:
    """Wakes in a stream of scores: a score ≥ threshold, then none counted for `refractory` vectors."""
    out: list[int] = []
    for i in np.flatnonzero(scores >= threshold):
        if not out or i > out[-1] + refractory - 1:
            out.append(int(i))
    return out


def activations(scores: np.ndarray, threshold: float = THRESHOLD, refractory: int = REFRACTORY_VECTORS) -> int:
    return len(wake_indices(scores, threshold, refractory))


def stream_windows(stream: np.ndarray) -> np.ndarray:
    """Every 16-vector window of a (vectors, 96) stream, one per 80 ms."""
    from numpy.lib.stride_tricks import sliding_window_view

    if len(stream) < FRAMES:
        return np.zeros((0, FRAMES, EMB), np.float32)
    return sliding_window_view(stream, FRAMES, axis=0).transpose(0, 2, 1)


class Sets:
    """The feature files of `features`, in memory."""

    def __init__(self, features: Path, negatives: Path | None = None):
        def load(name: str, required: bool = True) -> np.ndarray:
            path = features / f"{name}.npy"
            if not path.is_file():
                if required:
                    raise DataError(f"{path} is missing: run `features` first")
                return np.zeros((0, FRAMES, EMB), np.float32)
            return np.load(path, mmap_mode="r")

        self.train = {
            "positive": np.asarray(load("positive_train"), np.float32),
            "negative": np.asarray(load("negative_train"), np.float32),
            "background": load("background_train"),
        }
        for name, x in self.train.items():
            if len(x) == 0:
                raise DataError(f"no {name} training windows")
        for name in PERSONAL_BATCH:
            x = np.asarray(load(f"{name}_train", required=False), np.float32)
            if len(x):
                self.train[name] = x
        real = negative_features(negatives or features / "negatives")
        if real["train"]:  # the real speech, music and noise of `negatives.py` join the background
            self.train["background"] = stacked([self.train["background"], *real["train"]])
        self.batch_sizes = {k: n for k, n in (BATCH | PERSONAL_BATCH).items() if k in self.train}
        positive_test = np.asarray(load("positive_test"), np.float32)
        negative_test = np.asarray(load("negative_test", required=False), np.float32)
        # Even windows choose the checkpoint, odd ones measure the chosen model: never the same.
        self.positive_select, self.positive_test = positive_test[0::2], positive_test[1::2]
        self.negative_select, self.negative_test = negative_test[0::2], negative_test[1::2]
        stream = np.asarray(np.load(features / "background_validation.npy"), np.float32)
        stream = np.concatenate([stream, real["select"]])
        self.validation = stream_windows(stream)
        self.validation_hours = len(stream) * VECTOR_SECONDS / 3600
        # Held-out real negatives never seen by the selection: the threshold table's false wakes.
        self.speech_test = stream_windows(real["test"])
        self.speech_test_hours = len(real["test"]) * VECTOR_SECONDS / 3600
        if self.validation_hours == 0 or len(self.positive_test) == 0 or len(self.positive_select) == 0:
            raise DataError("no held-out positives or background: the model cannot be judged")

    def batch(self, rng: np.random.Generator):
        import torch

        xs, ys = [], []
        for name, n in self.batch_sizes.items():
            pool = self.train[name]
            xs.append(np.asarray(pool[rng.integers(0, len(pool), n)], np.float32))
            ys.append(np.full(n, 1.0 if name.endswith("positive") else 0.0, np.float32))
        return torch.from_numpy(np.concatenate(xs)), torch.from_numpy(np.concatenate(ys))


def negative_features(folder: Path) -> dict:
    """The real negatives' features (`negatives.py`): the training windows' files, opened as memory maps,
    and the held-out streams that choose the checkpoint (`select`) and measure it (`test`)."""
    streams = {part: [np.load(f) for f in sorted(folder.glob(f"*/*.{part}.npy"))] for part in ("select", "test")}
    return {
        "train": [np.load(f, mmap_mode="r") for f in sorted(folder.glob("*/*.train.npy"))],
        **{k: np.concatenate(v) if v else np.zeros((0, EMB), np.float32) for k, v in streams.items()},
    }


def stacked(parts: list[np.ndarray]) -> np.ndarray:
    """The parts one after the other in one float16 array, filled part by part: the background reaches
    a gigabyte with the real negatives, and `np.concatenate` of loaded copies would hold it twice."""
    out = np.empty((sum(len(p) for p in parts), FRAMES, EMB), np.float16)
    k = 0
    for p in parts:
        out[k : k + len(p)] = p
        k += len(p)
    return out


def sweep(positive: np.ndarray, negative: np.ndarray, streams: dict[str, tuple[np.ndarray, float]]) -> list[dict]:
    """Recall, close words accepted and false wakes per hour of each stream, at each of `THRESHOLDS`.

    `streams` maps a name to (scores of every window, hours): false wakes are counted as Jarvis
    counts them, one per refractory time.
    """
    rows = []
    for t in THRESHOLDS:
        row = {"threshold": t, "recall": round(float((positive >= t).mean()), 4) if len(positive) else None}
        row["close_words_accepted"] = round(float((negative >= t).mean()), 4) if len(negative) else None
        for name, (scores, hours) in streams.items():
            row[f"false_wakes_per_hour_{name}"] = round(activations(scores, t) / hours, 2) if hours else None
        rows.append(row)
    return rows


def threshold_for(rows: list[dict], stream: str, target: float) -> dict | None:
    """The lowest threshold of a sweep whose false wakes on `stream` stay at or under `target`."""
    key = f"false_wakes_per_hour_{stream}"
    under = [r for r in rows if r.get(key) is not None and r[key] <= target]
    return min(under, key=lambda r: r["threshold"]) if under else None


def model_scores(model, x: np.ndarray) -> np.ndarray:
    """The model's score of each window, by batches of 4,096."""
    import torch

    with torch.no_grad():
        dev = device_of(model)
        out = [model(torch.from_numpy(np.ascontiguousarray(x[i : i + 4096])).to(dev)) for i in range(0, len(x), 4096)]
    return torch.cat(out).cpu().numpy().ravel() if out else np.zeros(0, np.float32)


def device_of(model) -> str:
    return str(next(model.parameters()).device)


def pick_device(device: str) -> str:
    """`auto`: CUDA when torch sees a GPU, else the CPU."""
    import torch

    if device == "auto":
        return "cuda" if torch.cuda.is_available() else "cpu"
    if device == "cuda" and not torch.cuda.is_available():
        raise DataError("--device cuda, but torch sees no GPU (a CPU build of torch?)")
    return device


def evaluate(model, sets: Sets, final: bool = False) -> dict:
    """Recall, close words accepted and false wakes; on the selection half, or the test half when `final`."""
    pos, neg = (sets.positive_test, sets.negative_test) if final else (sets.positive_select, sets.negative_select)
    positive, negative, stream = (model_scores(model, x) for x in (pos, neg, sets.validation))
    return {
        "recall": float((positive >= THRESHOLD).mean()),
        "close_words_accepted": float((negative >= THRESHOLD).mean()) if len(negative) else None,
        "false_wakes_per_hour": activations(stream) / sets.validation_hours,
    }


def class_weights(y, negative_weight: float):
    """Each class's mean loss, the negatives' times `negative_weight`, as per-example weights.

    openWakeWord weighs each negative example by up to 1,500 against 1 for a positive. With 50
    positives among about 1,100 examples, the positives then carry under 1/5,000 of the loss, and on
    these data the model put every window under 0.5 within a few hundred steps, recall 0, whatever
    the activation (measured with ReLU and LeakyReLU, 1,500 steps, 2026-12-06). Weighing class means
    keeps the positives' share whatever the batch's mix.
    """
    import torch

    n = len(y)
    pos = (y == 1).sum().clamp(min=1)
    neg = (y == 0).sum().clamp(min=1)
    return torch.where(y == 1, n / pos, negative_weight * n / neg) / (1 + negative_weight)


def sequence(model, optimizer, sets, rng, steps, lr, max_negative_weight, first: bool, history: list) -> None:
    """One of openWakeWord's training sequences, recording each validation in `history`."""
    import torch

    weights = np.linspace(1, max_negative_weight, steps)
    start = steps - steps // 4 if first else 1
    checks = set(np.linspace(start, steps - 1, VALIDATIONS).astype(int).tolist())
    held_x, held_y = [], []
    for step in range(steps):
        for group in optimizer.param_groups:
            group["lr"] = learning_rate(step, steps, steps // 5, steps // 3, lr)
        x, y = (t.to(device_of(model)) for t in sets.batch(rng))
        with torch.no_grad():
            p = model(x).squeeze(1)
        keep = ((y == 0) & (p >= 0.001)) | ((y == 1) & (p < 0.999))  # only what is still wrong counts
        if keep.any():
            held_x.append(x[keep])
            held_y.append(y[keep])
        if sum(len(h) for h in held_y) >= 128:
            xb, yb = torch.cat(held_x), torch.cat(held_y)
            held_x, held_y = [], []
            w = class_weights(yb, float(weights[step]))
            optimizer.zero_grad()
            torch.nn.functional.binary_cross_entropy(model(xb).squeeze(1), yb, w).backward()
            optimizer.step()
        if step in checks:
            model.eval()
            metrics = evaluate(model, sets)
            model.train()
            history.append(
                {**metrics, "lr": lr, "step": step, "state": {k: v.clone() for k, v in model.state_dict().items()}}
            )


def best(history: list) -> dict:
    """The best recall under the false wake target, else the fewest false wakes; a checkpoint that
    wakes on nothing (recall 0) is never under the target, it has collapsed."""
    under = [h for h in history if h["false_wakes_per_hour"] <= TARGET_FALSE_WAKES_PER_HOUR and h["recall"] > 0]
    if under:
        return max(under, key=lambda h: (h["recall"], -h["false_wakes_per_hour"]))
    awake = [h for h in history if h["recall"] > 0] or history  # all collapsed: `run` refuses it
    return min(awake, key=lambda h: (h["false_wakes_per_hour"], -h["recall"]))


def run(
    data: Path,
    out: Path,
    steps: int,
    threads: int,
    seed: int,
    device: str = "cpu",
    max_negative_weight: float = MAX_NEGATIVE_WEIGHT,
    negatives: Path | None = None,
) -> dict:
    """Trains, exports `out` (ONNX: input (batch, 16, 96) → score (batch, 1)) and writes its report next to it."""
    import torch

    torch.manual_seed(seed)
    torch.set_num_threads(threads)
    rng = np.random.default_rng(seed)
    sets = Sets(data / "features", negatives)
    device = pick_device(device)
    model = network().to(device)
    optimizer = torch.optim.Adam(model.parameters(), lr=LR)
    history: list[dict] = []
    wall, cpu = time.time(), time.process_time()
    lr, negative_weight = LR, max_negative_weight
    for k, n in enumerate((steps, steps // 10, steps // 10)):
        if k > 0:
            lr /= 10
            if history and best(history)["false_wakes_per_hour"] > TARGET_FALSE_WAKES_PER_HOUR:
                negative_weight *= 2
        sequence(model, optimizer, sets, rng, n, lr, negative_weight, k == 0, history)
        print(f"  sequence {k + 1}: {n} steps, last { ({k: v for k, v in history[-1].items() if k != 'state'}) }")
    seconds = {"wall": round(time.time() - wall, 1), "cpu": round(time.process_time() - cpu, 1)}
    chosen = best(history)
    model.load_state_dict(chosen["state"])
    model.cpu()  # the export and the final measure on the CPU, where Jarvis runs it
    model.eval()
    report = {
        "steps": [steps, steps // 10, steps // 10],
        "threads": threads,
        "device": device,
        "max_negative_weight": max_negative_weight,
        "seed": seed,
        "seconds": seconds,
        "train_windows": {k: len(v) for k, v in sets.train.items()},
        "test_windows": {
            "select": {"positive": len(sets.positive_select), "negative": len(sets.negative_select)},
            "final": {"positive": len(sets.positive_test), "negative": len(sets.negative_test)},
        },
        "validation_hours": round(sets.validation_hours, 3),
        "chosen": {k: v for k, v in chosen.items() if k != "state"},
        "test": evaluate(model, sets, final=True),
        "thresholds": thresholds(model, sets),
        "history": [{k: v for k, v in h.items() if k != "state"} for h in history],
    }
    out.parent.mkdir(parents=True, exist_ok=True)
    out.with_suffix(".json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    if not chosen["recall"]:
        raise DataError(
            f"every checkpoint woke on no held-out positive (recall 0): the model collapsed, nothing exported. "
            f"{out.with_suffix('.json')} has its history; try a lower --max-negative-weight"
        )
    check_room(1_000_000, data)
    export_classifier(model, out)
    return report


def thresholds(model, sets: Sets) -> dict:
    """The sweep of `THRESHOLDS` on the test halves, with false wakes on the held-out real negatives
    when `negatives.py` prepared them (else the selection stream, which then chose the checkpoint too)."""
    positive, negative = model_scores(model, sets.positive_test), model_scores(model, sets.negative_test)
    streams = {"validation": (model_scores(model, sets.validation), sets.validation_hours)}
    stream = "validation"
    if sets.speech_test_hours:
        stream = "real_negatives"
        streams[stream] = (model_scores(model, sets.speech_test), sets.speech_test_hours)
    rows = sweep(positive, negative, streams)
    return {
        "real_negative_hours": round(sets.speech_test_hours, 2),
        "sweep": rows,
        "for_target": {f"{t:g}_per_hour": threshold_for(rows, stream, t) for t in FALSE_WAKE_TARGETS},
    }


def export_classifier(model, out: Path) -> None:
    """ONNX opset 13, input `input` (batch, 16, 96) → `score` (batch, 1): the contract Jarvis loads,
    for the main model and the verifier alike."""
    import torch

    torch.onnx.export(
        model,
        (torch.zeros(1, FRAMES, EMB),),
        str(out),
        opset_version=13,
        dynamo=False,
        input_names=["input"],
        output_names=["score"],
        dynamic_axes={"input": {0: "batch"}, "score": {0: "batch"}},
    )
