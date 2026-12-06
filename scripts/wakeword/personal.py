"""The human's own recordings: cut, checked, split, then used to train and judge (JAR-90).

The recording kit (`recording-kit/record.py`, outside the repository) writes an `out/` folder:
`labels.jsonl`, the series of « Jarvis » said on cue (`<speaker>/serie/blocNN__*.wav`, with each
cue's time in `cues_s`), one file per prompt (`<speaker>/<section>/<id>.wav`) and an hour of the
room (`ambient/*.wav`). From it:

1. **Cut.** Silero VAD finds the speech of each series block; each cue keeps the speech that starts
   after it, within the cue's interval. When the VAD hears speech through the whole interval
   (television behind), the take is the interval itself.
2. **Check.** Parakeet transcribes every take. A « Jarvis » take (`serie`, `wake`, `call`) is kept
   if Parakeet hears « Jarvis » or a near spelling of it (`JARVIS_LIKE`); a `near` or `mention` take
   if the transcript matches its prompt (`NEAR_MATCH`), and a `mention` only if « Jarvis » is heard
   in it. Parakeet's timestamps give the end of « Jarvis »: a positive training clip ends there.
3. **Split.** Within each series block and each prompt condition, one kept take in two trains and
   the other is held out to judge. The room's hour only judges.
4. **Features.** The training takes go through the synthetic clips' augmentations
   (`augment.py`), `rounds` windows each, into `features/personal_{positive,negative}_train.npy`;
   `train.py` draws from them in every batch, more often than from any synthetic clip. `near` and
   `mention` takes are hard negatives, as 2 s crops; a crop ending just after a mentioned « Jarvis »
   is left out, since it sounds the same as a call.
5. **Verifier** (`train_verifier`): openWakeWord's custom verifier, a logistic regression on
   standardized windows, trained on the human's training takes against their other speech and the
   background. Where the main model scores 0.1 or more, its score replaces the main one.
6. **Judge** (`evaluate`): the held-out takes stream through the features, as Jarvis would hear
   them; a take is a wake if one window reaches 0.5. Recall comes from the held-out « Jarvis »
   takes, close words accepted from the held-out `near` and `mention`, false wakes per hour from the
   room's hour; each with the main model alone and with the verifier.

Everything stays under `<data>/personal/` and `<data>/model/`: the human's voice never goes into the
repository, and the verifier, trained on it, is not published.
"""

from __future__ import annotations

import json
import re
import shutil
import time
import zipfile
from collections import defaultdict
from collections.abc import Callable
from pathlib import Path
from typing import NamedTuple

import numpy as np

from common import MODELS, SAMPLE_RATE, DataError, check_room, read_jsonl, read_wav, write_wav

HEARD = re.compile(r"j\W?arv|djarv|jervis", re.IGNORECASE)
"""How Parakeet spells « Jarvis » (JAR-89's check)."""
JARVIS_LIKE = re.compile(r"(?:dj|[jgtcz]h?)\W?[ae]\W?r?\W?[vb]i[sz]", re.IGNORECASE)
"""« Jarvis » and the spellings Parakeet gives a « Jarvis » it half hears (Javis, Charvis, Tavis…):
a take recorded on a « Jarvis » cue is kept when its transcript has one."""
NEAR_MATCH = 0.5
"""A `near` or `mention` take is kept when its transcript matches the prompt this much (difflib ratio,
lower case, no accents or punctuation): a close word is judged by what was said, Jarvis or not."""

POSITIVE_SECTIONS = ("serie", "wake", "call")
SERIE_INTERVAL_SECONDS = 2.5
"""Seconds between cues, when a series label does not say (the web kit's `INTERVAL`)."""
MENTIONED = re.compile(r"\bjarvis\b", re.IGNORECASE)
"""A web kit `piege` naming Jarvis (« J'ai demandé à Jarvis… ») is a mention; « Jarvisse » is a close word."""
NEGATIVE_SECTIONS = ("near", "mention")
LEAD_SECONDS, TAIL_SECONDS = 1.5, 0.2
"""A positive training clip: up to 1.5 s before the end of « Jarvis », 0.2 s after."""
PAD_SECONDS = 0.25
"""Speech found by the VAD in a series block, widened by this much on each side."""
SATURATED = 0.9
"""A cue whose VAD speech covers 90 % of its interval or more is taken whole."""
CROP_SECONDS, CROP_STEP_SECONDS = 2.0, 1.0
MENTION_GUARD = (-0.1, 0.5)
"""Seconds around the end of a mentioned « Jarvis » where a negative crop may not end."""
EVAL_LEAD_SECONDS = 1.0
"""Quiet before a held-out take, at its own noise floor: a window can end just after an early « Jarvis »."""
SERIE_BEFORE_SECONDS = 0.3
VERIFIER_TRIGGER = 0.1
"""openWakeWord's `custom_verifier_threshold` default: where the main score reaches it, the verifier's
score replaces it."""
VERIFIER_STEPS, VERIFIER_LR, VERIFIER_DECAY = 2000, 1e-3, 1e-2
VERIFIER_BACKGROUND = 4
"""Background windows per positive window among the verifier's negatives."""


class Heard(NamedTuple):
    """Parakeet's transcript of a take, with each token's start and duration in seconds."""

    text: str
    tokens: list[str]
    timestamps: list[float]
    durations: list[float]


Vad = Callable[[np.ndarray], list[tuple[float, float]]]
Asr = Callable[[np.ndarray], Heard]


class SileroVad:
    """Speech segments (start, end) in seconds, from Silero VAD v6 (`models.lock`: `silero-vad-v6`)."""

    def __init__(self, threads: int = 1):
        import sherpa_onnx as so

        model = MODELS / "silero-vad-v6" / "silero_vad.onnx"
        if not model.is_file():
            raise DataError(f"{model} is missing: install `silero-vad-v6` from models.lock")
        self.config = so.VadModelConfig()
        self.config.silero_vad.model = str(model)
        self.config.silero_vad.min_silence_duration = 0.25
        self.config.silero_vad.min_speech_duration = 0.1
        self.config.sample_rate = SAMPLE_RATE
        self.config.num_threads = threads
        self.so = so

    def __call__(self, audio: np.ndarray) -> list[tuple[float, float]]:
        vad = self.so.VoiceActivityDetector(self.config, buffer_size_in_seconds=len(audio) / SAMPLE_RATE + 10)
        window = self.config.silero_vad.window_size
        for i in range(0, len(audio), window):
            vad.accept_waveform(audio[i : i + window])
        vad.flush()
        segments = []
        while not vad.empty():
            s = vad.front
            segments.append((s.start / SAMPLE_RATE, (s.start + len(s.samples)) / SAMPLE_RATE))
            vad.pop()
        return segments


class Parakeet:
    """Parakeet TDT 0.6B v3 (`models.lock`: `parakeet-tdt-0.6b-v3-int8`), offline."""

    PAD_SECONDS = 0.5
    """Parakeet misses words at the very edge of a clip: half a second of silence on each side."""

    def __init__(self, threads: int = 2):
        import sherpa_onnx as so

        d = MODELS / "parakeet-tdt-0.6b-v3-int8"
        if not d.is_dir():
            raise DataError(f"{d} is missing: install `parakeet-tdt-0.6b-v3-int8` from models.lock")
        self.recognizer = so.OfflineRecognizer.from_transducer(
            encoder=str(d / "encoder.int8.onnx"),
            decoder=str(d / "decoder.int8.onnx"),
            joiner=str(d / "joiner.int8.onnx"),
            tokens=str(d / "tokens.txt"),
            num_threads=threads,
            model_type="nemo_transducer",
        )

    def __call__(self, audio: np.ndarray) -> Heard:
        pad = np.zeros(int(self.PAD_SECONDS * SAMPLE_RATE), np.float32)
        stream = self.recognizer.create_stream()
        stream.accept_waveform(SAMPLE_RATE, np.concatenate([pad, audio.astype(np.float32), pad]))
        self.recognizer.decode_stream(stream)
        r = stream.result
        return Heard(r.text, list(r.tokens), [t - self.PAD_SECONDS for t in r.timestamps], list(r.durations))


# --- cutting -----------------------------------------------------------------------------------


def cue_segment(segments: list[tuple[float, float]], cue: float, interval: float) -> tuple[float, float] | None:
    """The speech that starts after a cue, within its interval (« Hey… Jarvis » may be two segments).

    Speech that started before the cue is the previous call's; but speech over 90 % of the interval
    (television) makes the take the whole interval.
    """
    lo, hi = cue, cue + interval
    if any(min(e, hi) - max(s, lo) >= SATURATED * interval for s, e in segments):
        return (lo, hi)
    inside = [(s, min(e, hi)) for s, e in segments if lo <= s < hi]
    if not inside:
        return None
    return (inside[0][0], max(e for _, e in inside))


def jarvis_end(heard: Heard) -> float | None:
    """When the first « Jarvis » Parakeet heard ends, in seconds; None if it heard none."""
    joined, owner = "", []
    for k, token in enumerate(heard.tokens):
        joined += token
        owner += [k] * len(token)
    m = JARVIS_LIKE.search(joined)
    if m is None:
        return None
    k = owner[m.end() - 1]
    while k + 1 < len(heard.tokens) and heard.tokens[k + 1][:1].isalnum():  # the rest of the word
        k += 1
    return heard.timestamps[k] + heard.durations[k]


def negative_crops(n: int, jarvis_end: float | None) -> list[tuple[int, int]]:
    """2 s crops every second of a negative take of `n` samples, minus those ending just after `jarvis_end`."""
    size, step = int(CROP_SECONDS * SAMPLE_RATE), int(CROP_STEP_SECONDS * SAMPLE_RATE)
    if n <= size:
        return [(0, n)]
    ends = list(range(size, n + 1, step))
    if ends[-1] != n:
        ends.append(n)
    if jarvis_end is not None:
        lo, hi = jarvis_end + MENTION_GUARD[0], jarvis_end + MENTION_GUARD[1]
        ends = [e for e in ends if not lo <= e / SAMPLE_RATE <= hi]
    return [(e - size, e) for e in ends]


def split(rows: list[dict]) -> None:
    """Sets `split` on each row: in each `group`, by `order`, one take in two trains, the next judges."""
    groups: dict[str, list[dict]] = defaultdict(list)
    for r in rows:
        groups[r["group"]].append(r)
    for members in groups.values():
        for k, r in enumerate(sorted(members, key=lambda r: r["order"])):
            r["split"] = "train" if k % 2 == 0 else "eval"


def quiet_like(audio: np.ndarray, seconds: float, rng: np.random.Generator) -> np.ndarray:
    """Noise at the take's own floor (its quietest 100 ms, 10th percentile)."""
    win = SAMPLE_RATE // 10
    n = max(len(audio) // win, 1)
    rms = np.sqrt(np.mean(np.resize(audio, n * win).reshape(n, win).astype(np.float64) ** 2, axis=1))
    level = float(np.percentile(rms, 10))
    return (rng.normal(size=int(seconds * SAMPLE_RATE)) * level).astype(np.float32)


# --- preparing the takes ---------------------------------------------------------------------------


def extract(archive: Path, dest: Path) -> None:
    """Unzips `archive` into `dest`, refusing any entry that would land outside it."""
    with zipfile.ZipFile(archive) as z:
        base = dest.resolve()
        for info in z.infolist():
            if not (base / info.filename).resolve().is_relative_to(base):
                raise DataError(f"{archive}: {info.filename} would land outside {dest}")
        dest.mkdir(parents=True, exist_ok=True)
        check_room(sum(i.file_size for i in z.infolist()), dest)
        z.extractall(dest)


def unpack(recordings: Path, dest: Path) -> Path:
    """The kit folder holding `labels.jsonl`: `recordings` itself, or found in it once unzipped into
    `dest/<zip name>`."""
    if recordings.is_dir():
        root = recordings
    else:
        root = dest / recordings.stem
        extract(recordings, root)
    found = sorted(root.rglob("labels.jsonl"))
    if len(found) != 1:
        raise DataError(f"{recordings}: expected one labels.jsonl, found {len(found)}")
    return found[0].parent


def section_of(lab: dict) -> str:
    """The section of a label: the web kit's `piege` is a `mention` when its text names Jarvis, else `near`."""
    if lab.get("section") == "piege":
        return "mention" if MENTIONED.search(lab.get("text", "")) else "near"
    return lab.get("section", "")


def candidate_takes(root: Path, vad: Vad, prefix: str = "") -> list[tuple[dict, np.ndarray, np.ndarray | None]]:
    """Every take of a kit folder: (row, audio to check and train on, held-out audio or None for prompts).

    Reads both kits: `record.py`'s `out/` (`serie/blocNN__*.wav`, sections `wake`, `call`, `near`,
    `mention`) and the web page's zip (`serie/blocNN/bloc.wav`, section `piege`). The page's per-cue
    clips (`serie-clip`) are not used: the cues are cut again from `bloc.wav` with the VAD. `mesure`,
    `req` and `short` takes do not concern the wake word. `prefix` keeps ids unique across zips.
    """
    # Rows without audio (the page's `session`) are skipped; a redone take: the last row wins.
    labels = {lab["audio"]: lab for lab in read_jsonl(root / "labels.jsonl") if "audio" in lab}
    takes = []
    for lab in labels.values():
        section, speaker, note = section_of(lab), lab.get("speaker", ""), lab.get("note", "")
        path = Path(lab["audio"])
        if section == "serie":
            audio = read_wav(root / lab["audio"])
            segments = vad(audio)
            block = path.parent.name if path.stem == "bloc" else path.stem.split("__")[0]
            for k, cue in enumerate(lab["cues_s"]):
                row = {
                    "id": f"{prefix}{speaker}-{block}-{k:02d}",
                    "section": section,
                    "speaker": speaker,
                    "condition": note,
                    "group": f"{prefix}serie/{speaker}/{block}",
                    "order": k,
                    "source": lab["audio"],
                    "cue_s": cue,
                }
                interval = lab.get("interval_s", SERIE_INTERVAL_SECONDS)
                seg = cue_segment(segments, cue, interval)
                lo = int(max(0.0, cue - SERIE_BEFORE_SECONDS) * SAMPLE_RATE)
                held = audio[lo : int((cue + interval) * SAMPLE_RATE)]
                if seg is None:
                    takes.append(({**row, "kept": False, "reason": "no speech after the cue"}, np.zeros(0), held))
                    continue
                row["vad_saturated"] = seg == (cue, cue + interval)
                a = int(max(cue - PAD_SECONDS, seg[0] - PAD_SECONDS, 0) * SAMPLE_RATE)
                b = int(min(cue + interval, seg[1] + PAD_SECONDS) * SAMPLE_RATE)
                takes.append((row, audio[a:b], held))
        elif section in POSITIVE_SECTIONS or section in NEGATIVE_SECTIONS:
            name = lab.get("id", path.stem)
            row = {
                "id": f"{prefix}{speaker}-{name}",
                "section": section,
                "speaker": speaker,
                "condition": note,
                "group": f"{prefix}{section}/{speaker}/{note}",
                "order": name,
                "source": lab["audio"],
                "text": lab.get("text", ""),
            }
            takes.append((row, read_wav(root / lab["audio"]), None))
        elif section == "ambient":
            path = (root / lab["audio"]).resolve()
            row = {"id": f"{prefix}{speaker}-{path.stem}", "section": section, "group": "ambient", "order": path.stem}
            takes.append(
                ({**row, "label": "ambient", "kept": True, "split": "eval", "eval_file": str(path)}, None, None)
            )
    return takes


def plain(text: str) -> str:
    """Lower case, no accents, letters and digits only, single spaces."""
    import unicodedata

    text = unicodedata.normalize("NFKD", text.lower())
    return " ".join(re.sub(r"[^a-z0-9]+", " ", "".join(c for c in text if not unicodedata.combining(c))).split())


def check(row: dict, audio: np.ndarray, asr: Asr) -> float | None:
    """Parakeet's verdict on a take, set in `row` (`kept`, `reason`, `heard`); the end of « Jarvis » if heard."""
    from difflib import SequenceMatcher

    heard = asr(audio)
    end = jarvis_end(heard)
    row["heard"] = heard.text
    row["label"] = "positive" if row["section"] in POSITIVE_SECTIONS else "negative"
    reasons = []
    if row["section"] in NEGATIVE_SECTIONS:
        match = SequenceMatcher(None, plain(heard.text), plain(row["text"])).ratio()
        row["match"] = round(match, 2)
        if match < NEAR_MATCH:
            reasons.append(f"does not match the prompt ({heard.text!r}, {match:.2f})")
    if row["section"] != "near" and end is None:
        reasons.append(f"no Jarvis heard ({heard.text!r})")
    row["kept"], row["reason"] = not reasons, "; ".join(reasons)
    return end


def prepare(roots: Path | list[Path], out: Path, vad: Vad, asr: Asr, seed: int = 1) -> list[dict]:
    """Cuts, checks and splits the takes of one kit folder or several (one per person) into `out`
    (`train/`, `eval/`, `takes.jsonl`); returns the rows."""
    roots = [roots] if isinstance(roots, Path) else roots
    if out.exists():
        for sub in ("train", "eval"):
            shutil.rmtree(out / sub, ignore_errors=True)
    rng = np.random.default_rng(seed)
    rows, audio_of = [], {}
    takes = [
        t for i, root in enumerate(roots) for t in candidate_takes(root, vad, f"r{i + 1}-" if len(roots) > 1 else "")
    ]
    for row, audio, held in takes:
        rows.append(row)
        if row["section"] == "ambient":
            continue
        if "kept" in row:  # a cue with no speech
            row["label"] = "positive"
            continue
        row["jarvis_end_s"] = check(row, audio, asr)
        audio_of[row["id"]] = (audio, held)
    split([r for r in rows if r["kept"] and r["section"] != "ambient"])
    for row in rows:
        if row["section"] == "ambient" or not row["kept"]:
            continue
        audio, held = audio_of[row["id"]]
        end = row.pop("jarvis_end_s")
        if row["split"] == "train" and row["label"] == "positive":
            e = int(end * SAMPLE_RATE)
            clip = audio[max(0, e - int(LEAD_SECONDS * SAMPLE_RATE)) : e + int(TAIL_SECONDS * SAMPLE_RATE)]
            row["train_files"] = [f"train/{row['id']}.wav"]
            write_wav(out / row["train_files"][0], clip)
        elif row["split"] == "train":
            row["train_files"] = []
            for c, (a, b) in enumerate(negative_crops(len(audio), end)):
                row["train_files"].append(f"train/{row['id']}-{c}.wav")
                write_wav(out / row["train_files"][-1], audio[a:b])
        else:
            source = audio if held is None else held
            row["eval_file"] = f"eval/{row['id']}.wav"
            write_wav(out / row["eval_file"], np.concatenate([quiet_like(source, EVAL_LEAD_SECONDS, rng), source]))
    for row in rows:
        row.pop("jarvis_end_s", None)
    out.mkdir(parents=True, exist_ok=True)
    (out / "takes.jsonl").write_text("".join(json.dumps(r, ensure_ascii=False) + "\n" for r in rows), "utf-8")
    return rows


def summary(rows: list[dict]) -> dict:
    """Kept and dropped takes per section and split."""
    counts: dict[str, dict[str, int]] = defaultdict(lambda: defaultdict(int))
    for r in rows:
        counts[r["section"]][r.get("split", "dropped") if r["kept"] else "dropped"] += 1
    return {k: dict(v) for k, v in counts.items()}


def personal_features(data: Path, threads: int, rounds: int, seed: int) -> dict:
    """Augmented windows of the training takes, into `features/personal_{positive,negative}_train.npy`."""
    from augment import Backgrounds
    from features import OwwFeatures, clip_features, held_out

    out = data / "personal"
    rows = [r for r in read_jsonl(out / "takes.jsonl") if r["kept"] and r.get("split") == "train"]
    backgrounds = Backgrounds([f for f in sorted((data / "background").glob("*/*.wav")) if not held_out(f)])
    feats = OwwFeatures(threads)
    (data / "features").mkdir(parents=True, exist_ok=True)
    report = {"rounds": rounds}
    for label in ("positive", "negative"):
        clips = [{"id": Path(f).stem, "file": f} for r in rows if r["label"] == label for f in r["train_files"]]
        if not clips:
            continue
        x, t_aug, t_feat = clip_features(clips, out, feats, backgrounds, rounds, seed)
        np.save(data / "features" / f"personal_{label}_train.npy", x)
        report[label] = {"clips": len(clips), "windows": len(x), "cpu_seconds": round(t_aug + t_feat, 1)}
    return report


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

    from train import pick_device

    device = pick_device(device)
    f = data / "features"
    paths = [f / "personal_positive_train.npy", f / "personal_negative_train.npy", f / "background_train.npy"]
    for p in paths:
        if not p.is_file():
            raise DataError(f"{p} is missing: run `personal` (and `features` for the background) first")
    pos, neg, background = (np.load(p, mmap_mode="r") for p in paths)
    rng = np.random.default_rng(seed)
    pick = rng.choice(len(background), min(len(background), VERIFIER_BACKGROUND * len(pos)), replace=False)
    x = np.concatenate([pos, neg, background[np.sort(pick)]]).astype(np.float32).reshape(-1, 16 * 96)
    y = np.concatenate([np.ones(len(pos)), np.zeros(len(neg) + len(pick))]).astype(np.float32)
    torch.manual_seed(seed)
    xt, yt = torch.from_numpy(x).to(device), torch.from_numpy(y).to(device)
    model = verifier_network(xt.mean(0), xt.std(0) + 1e-6).to(device)
    weight = torch.where(yt == 1, len(y) / (2 * len(pos)), len(y) / (2 * (len(y) - len(pos))))
    optimizer = torch.optim.Adam(model.parameters(), lr=VERIFIER_LR, weight_decay=VERIFIER_DECAY)
    t0 = time.process_time()
    for _ in range(steps):
        optimizer.zero_grad()
        loss = torch.nn.functional.binary_cross_entropy(model(xt.view(-1, 16, 96)).squeeze(1), yt, weight)
        loss.backward()
        optimizer.step()
    model.eval()
    with torch.no_grad():
        p = model(xt.view(-1, 16, 96)).squeeze(1).cpu().numpy()
    model.cpu()
    out.parent.mkdir(parents=True, exist_ok=True)
    torch.onnx.export(
        model,
        (torch.zeros(1, 16, 96),),
        str(out),
        opset_version=13,
        dynamo=False,
        input_names=["input"],
        output_names=["score"],
        dynamic_axes={"input": {0: "batch"}, "score": {0: "batch"}},
    )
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
        w = np.ascontiguousarray(stream_windows(feats.embeddings(read_wav(path))), np.float32)
        if len(w) == 0:
            return np.zeros(0), None if verifier is None else np.zeros(0)
        m = main.run(None, {"input": w})[0].ravel()
        return m, None if verifier is None else verifier.run(None, {"input": w})[0].ravel()

    stages = ("main",) if verifier is None else ("main", "with_verifier")
    groups: dict[str, dict[str, list[bool]]] = defaultdict(lambda: defaultdict(list))
    hours, false_wakes = 0.0, {s: [] for s in stages}
    for r in rows:
        m, v = scores(out / r["eval_file"])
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
    (out / "evaluation.json").write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    return report
