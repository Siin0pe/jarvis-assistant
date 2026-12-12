"""The « Jarvis » wake word: training data (JAR-89), feature models and training (JAR-90).

    python scripts/wakeword/wakeword.py download              # open negatives, with their SHA-256
    python scripts/wakeword/wakeword.py generate --positives 3000 --negatives 3000
    python scripts/wakeword/wakeword.py features --limit 200  # a trial: CPU time per clip
    python scripts/wakeword/wakeword.py check                 # Parakeet transcripts of a sample per engine
    python scripts/wakeword/wakeword.py feature-models --weights google.npz  # see extract_google.py
    python scripts/wakeword/wakeword.py train                 # the classifier, on CPU
    python scripts/wakeword/wakeword.py personal --recordings out.zip  # a speaker's own takes (then train)
    python scripts/wakeword/wakeword.py verifier              # the personal verifier
    python scripts/wakeword/wakeword.py evaluate              # recall and false wakes on the speaker's takes
    python scripts/wakeword/wakeword.py build --synthetic s.zip --recordings out.zip --out run1  # all, on the tower
    python scripts/wakeword/wakeword.py negatives --out negatives  # ~100 h of real speech, music, noise
    python scripts/wakeword/wakeword.py status

Everything goes to `JARVIS_WAKEWORD_DATA` (default
`~/.local/share/jarvis-bench/wakeword`), 2 GB at most; nothing goes into
the repository. Sources and licenses: docs/research/wakeword-data.md.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import os
import random
import shutil
import sys
import tempfile
from collections import Counter
from pathlib import Path

from common import (
    BUDGET_BYTES,
    DATA,
    MIN_FREE_BYTES,
    MODELS,
    SAMPLE_RATE,
    DataError,
    decode,
    folder_size,
    read_jsonl,
    read_wav,
    write_wav,
)
from sources import speaker
from train import MAX_NEGATIVE_WEIGHT

VOICES_DIR = Path(os.environ.get("JARVIS_BENCH_VOICES", "~/.local/share/jarvis-bench/voices")).expanduser()
"""Reference recordings of the TTS bench (JAR-86), with the license of each in their SOURCES.md."""

BENCH_REFERENCES = {
    "alba": ("en-alba.wav", "CC-BY-4.0 (kyutai/tts-voices, alba-mackenna/casual.wav)", False),
    "marius": ("en-marius.wav", "CC0 (kyutai/tts-voices, voice-donations/Selfie.wav)", True),
    "estelle": ("fr-estelle.wav", "CC0 (kyutai/tts-voices, unmute-prod-website/developpeuse-3.wav)", False),
}
"""fr-cml-10087.wav is left out: its enhancement's license is not stated."""

ENGINES = ("coqui", "ljs", "supertonic", "pocket")
ALL_ENGINES = (*ENGINES, "espeak")
REFERENCE_SECONDS = (6.0, 12.0)


def references(data: Path, count: int) -> list[tuple[str, Path, str, bool]]:
    """Pocket TTS voices: the bench's references, then `count` speakers of the downloaded speech.

    One file per LibriSpeech speaker and FLEURS files taken in name order, 6 to 12 s long. One
    LibriSpeech speaker in three is held out for the test split; FLEURS names no speaker, so two
    of its files may be one person: none is held out. Fewer than `count` speakers is an error
    (run `download` first), as the plan depends on the voices.
    """
    out = []
    refs = data / "references"
    for name, (file, lic, held) in BENCH_REFERENCES.items():
        if (VOICES_DIR / file).is_file():
            out.append((name, prepare_reference(VOICES_DIR / file, refs / f"bench-{name}.wav"), lic, held))
    lists: dict[str, list[tuple[str, Path, str]]] = {}
    for source, lic in (
        ("mini-librispeech-dev-clean-2", "CC-BY-4.0 (Mini LibriSpeech)"),
        ("fleurs-fr-dev", "CC-BY-4.0 (FLEURS fr)"),
    ):
        seen = set()
        picked = lists.setdefault(source, [])
        for path in sorted((data / "background" / source).glob("*.wav")):
            who = speaker(source, path.stem)
            seconds = path.stat().st_size / (2 * SAMPLE_RATE)
            if who not in seen and REFERENCE_SECONDS[0] <= seconds <= REFERENCE_SECONDS[1]:
                seen.add(who)
                name = path.name.split("-")[0] if source.startswith("mini") else path.name
                picked.append((f"{source.split('-')[0]}-{name}", path, lic))
    # Alternate English and French speakers so a small count gets both.
    en, fr = lists["mini-librispeech-dev-clean-2"], lists["fleurs-fr-dev"]
    mixed = [p for pair in zip(en, fr, strict=False) for p in pair] + en[len(fr) :] + fr[len(en) :]
    if len(mixed) < count:
        raise DataError(f"{len(mixed)} speakers for Pocket TTS in the downloaded speech, {count} asked: run `download`")
    held_en = {name for name, _, _ in en[2::3]}  # one LibriSpeech speaker in three
    out += [(name, path, lic, name in held_en) for name, path, lic in mixed[:count]]
    return out


def prepare_reference(src: Path, dest: Path) -> Path:
    """A 16 kHz copy of a reference recording (the bench's are 24 kHz)."""
    if not dest.is_file():
        write_wav(dest, decode(src.read_bytes())[: int(REFERENCE_SECONDS[1] * SAMPLE_RATE)])
    return dest


def cmd_download(args: argparse.Namespace) -> None:
    from sources import SOURCES, fetch

    wanted = set(args.sources) if args.sources else None
    unknown = (wanted or set()) - {s.id for s in SOURCES}
    if unknown:
        raise DataError(f"unknown sources: {sorted(unknown)}")
    for source in SOURCES:
        if (wanted is None and source.default) or (wanted is not None and source.id in wanted):
            print(f"{source.id} ({source.size / 1e6:.0f} MB, {source.license})", flush=True)
            print(f"  {fetch(source, args.data, args.keep_archives)}", flush=True)


def cmd_generate(args: argparse.Namespace) -> None:
    from generate import merge_metadata, plan, render
    from voices import roster

    refs = references(args.data, args.references) if "pocket" in args.engines else []
    voices = roster(args.engines, refs)
    clips = []
    for label, n in (("positive", args.positives), ("negative", args.negatives)):
        clips += plan(voices, label, math.ceil(n / args.pitches), args.pitches, args.seed)
    out = args.data / "clips"
    print(f"{len(voices)} voices, {len(clips)} clips planned", flush=True)
    merge_metadata(out)  # rows of an interrupted run first
    render(out, args.data, clips, voices, args.jobs, args.threads, args.provider)
    write_manifest(out, merge_metadata(out), args)


def write_manifest(out: Path, kept: list[dict], args: argparse.Namespace) -> None:
    """Counts, the voices of the kept clips (earlier runs included) with the license each clip
    recorded, and a SHA-256 over every clip (name and bytes)."""
    voices: dict[str, dict] = {}
    for row in kept:
        if "license" not in row:
            raise DataError(f"{row['id']} records no license: generate it again")
        voice = voices.setdefault(row["voice"], {"engine": row["engine"], "license": row["license"], "splits": []})
        if row["split"] not in voice["splits"]:
            voice["splits"].append(row["split"])
    digest = hashlib.sha256()
    for row in sorted(kept, key=lambda r: r["id"]):
        digest.update(row["id"].encode())
        digest.update((out / row["file"]).read_bytes())
    counts = Counter()
    for row in kept:
        for key in (
            row["label"],
            f"{row['label']}/{row['split']}",
            f"{row['label']}/{row['lang']}",
            f"{row['label']}/{row['engine']}",
        ):
            counts[key] += 1
    dropped = out / "dropped.jsonl"
    manifest = {
        "generator": "scripts/wakeword/wakeword.py generate",
        "seed": args.seed,
        "engines": args.engines,
        "voices": dict(sorted(voices.items())),
        "counts": dict(sorted(counts.items())),
        "seconds": round(sum(r["seconds"] for r in kept), 1),
        "dropped": len(read_jsonl(dropped)),
        "sha256_clips": digest.hexdigest(),
    }
    (out / "manifest.json").write_text(json.dumps(manifest, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    for key, n in sorted(counts.items()):
        print(f"  {key}: {n}")


def cmd_features(args: argparse.Namespace) -> None:
    from features import run

    run(args.data, args.threads, args.rounds, args.limit, args.seed_features, not args.no_background, args.provider)


def cmd_feature_models(args: argparse.Namespace) -> None:
    """Builds openWakeWord's two feature models from Google's weights and torchaudio (ADR-0037)."""
    import numpy as np

    from feature_models import FEATURE_MODELS, export
    from features import FEATURES_ID

    if not args.weights.is_file():
        raise DataError(f"{args.weights} is missing: run extract_google.py first (see its docstring)")
    out = MODELS / FEATURES_ID
    out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=out) as tmp:  # an installed copy is replaced only by a checked build
        built = export(Path(tmp), dict(np.load(args.weights)))
        for name, sha in built.items():
            if sha != FEATURE_MODELS[name]:
                raise DataError(f"{name}: SHA-256 {sha}, expected {FEATURE_MODELS[name]} (other torch or onnx?)")
        for name, sha in built.items():
            (Path(tmp) / name).replace(out / name)
            print(f"  {name}: {sha}")


def cmd_train(args: argparse.Namespace) -> None:
    from train import run

    report = run(
        args.data,
        args.data / "model" / "jarvis.onnx",
        args.steps,
        args.threads,
        args.seed_train,
        args.device,
        args.max_negative_weight,
    )
    print(f"  {report['seconds']}, chosen {report['chosen']}, test {report['test']}")


def cmd_check(args: argparse.Namespace) -> None:
    """Transcribes a sample of clips per engine with Parakeet: how many are heard as « Jarvis »."""
    from personal import HEARD, Parakeet

    transcribe = Parakeet(args.threads)
    clips = args.data / "clips"
    rows = read_jsonl(clips / "metadata.jsonl")
    report = {}
    for label in ("positive", "negative"):
        for engine in sorted({r["engine"] for r in rows}):
            subset = [r for r in rows if r["label"] == label and r["engine"] == engine]
            sample = random.Random(engine).sample(subset, min(args.per_engine, len(subset)))
            if not sample:
                continue
            hits, examples = 0, []
            for row in sample:
                text = transcribe(read_wav(clips / row["file"])).text
                hits += bool(HEARD.search(text))
                examples.append(f"{row['text']} -> {text}")
            report[f"{label}/{engine}"] = {
                "clips": len(sample),
                "heard_jarvis": round(hits / len(sample), 2),
                "examples": examples[:5],
            }
            print(f"{label}/{engine}: {hits}/{len(sample)} heard as « Jarvis »", flush=True)
    (clips / "check.json").write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def cmd_personal(args: argparse.Namespace) -> None:
    """A speaker's own recordings: cut, checked, split, and their training features."""
    import personal

    rows, features = personal.run(args.data, args.recordings, args.threads, args.rounds, args.seed_features)
    print(json.dumps(personal.summary(rows), indent=2))
    for r in rows:
        if not r["kept"]:
            print(f"  dropped {r['id']}: {r['reason']}")
    print(json.dumps(features, indent=2))


def cmd_verifier(args: argparse.Namespace) -> None:
    from verifier import train_verifier

    print(json.dumps(train_verifier(args.data, args.data / "model" / "jarvis-verifier.onnx"), indent=2))


def cmd_evaluate(args: argparse.Namespace) -> None:
    from verifier import evaluate

    report = evaluate(args.data, args.threads)
    times = {k for k in report if k.startswith("false_wakes_") and not k.startswith("false_wakes_per_hour")}
    print(json.dumps({k: v for k, v in report.items() if k not in times}, indent=2, ensure_ascii=False))
    print(f"  details, with each false wake's time: {args.data / 'personal' / 'evaluation.json'}")


def cmd_build(args: argparse.Namespace) -> None:
    """The whole training in one command, for the tower: synthetic zip(s) and the kit's zip in,
    the two .onnx, their SHA-256 and the report on the held-out real takes out."""
    import time

    import personal
    import verifier
    from common import sha256_file, use_tower_budget
    from feature_models import FEATURE_MODELS
    from features import FEATURES_ID
    from train import pick_device, run

    use_tower_budget()  # the tower's disk, not the reference machine's 2 GB: the zip, rounds and negatives
    out = args.out
    data = out / "data"
    if data.exists() and any(data.iterdir()):
        raise DataError(f"{data} is not empty: give a new --out folder")
    device = pick_device(args.device)
    stages: dict[str, float] = {}

    def stage(name: str, t0: float) -> None:
        stages[name] = round(time.time() - t0, 1)
        print(f"== {name}: {stages[name]} s", flush=True)

    t0 = time.time()
    for archive in args.synthetic:
        personal.extract(archive, data)
    missing = [
        n
        for n in ("positive_train", "negative_train", "background_train", "positive_test", "background_validation")
        if not (data / "features" / f"{n}.npy").is_file()
    ]
    if missing:
        raise DataError(f"the synthetic zip lacks features/{', '.join(missing)}.npy")
    stage("unzip", t0)
    rounds_report = None
    if args.synthetic_rounds > 0:
        from features import add_rounds

        t0 = time.time()
        rounds_report = add_rounds(data, args.synthetic_rounds, args.jobs, args.seed)
        stage("synthetic_rounds", t0)
    negatives_report = None
    if args.negatives is not None:
        from negatives import run as prepare_negatives

        t0 = time.time()
        negatives_report = prepare_negatives(args.negatives, args.jobs, 1)
        stage("negatives", t0)
    t0 = time.time()
    rows, features = personal.run(data, args.recordings, args.threads, args.rounds, args.seed)
    stage("recordings", t0)
    t0 = time.time()
    main = run(
        data,
        out / "jarvis.onnx",
        args.steps,
        args.threads,
        args.seed,
        device,
        args.max_negative_weight,
        args.negatives,
    )
    stage("train", t0)
    t0 = time.time()
    verifier_report = verifier.train_verifier(data, out / "jarvis-verifier.onnx", device=device)
    stage("verifier", t0)
    t0 = time.time()
    evaluation = verifier.evaluate(data, args.threads, out / "jarvis.onnx", out / "jarvis-verifier.onnx")
    stage("evaluate", t0)
    sums = {name: sha256_file(out / name) for name in ("jarvis.onnx", "jarvis-verifier.onnx")}
    (out / "SHA256SUMS").write_text("".join(f"{h}  {n}\n" for n, h in sums.items()), encoding="utf-8")
    report = {
        "device": device,
        "seconds": stages,
        "sha256": sums,
        "feature_models": {"id": FEATURES_ID, "sha256": FEATURE_MODELS},
        "takes": personal.summary(rows),
        "dropped": [{"id": r["id"], "reason": r["reason"]} for r in rows if not r["kept"]],
        "personal_features": features,
        "negatives_hours": negatives_report,
        "synthetic_rounds": rounds_report,
        "main": {k: v for k, v in main.items() if k != "history"},
        "verifier": verifier_report,
        "evaluation": evaluation,
    }
    (out / "report.json").write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    keys = [k for k in evaluation if k.startswith(("recall_", "close_words_", "false_wakes_per_hour_"))]
    print(json.dumps({k: evaluation[k] for k in keys} | {"ambient_hours": evaluation["ambient_hours"]}, indent=2))
    print("thresholds (synthetic test positives, held-out real negatives):")
    print(json.dumps(main["thresholds"]["for_target"], indent=2))
    print(f"{out / 'jarvis.onnx'}, {out / 'jarvis-verifier.onnx'}, SHA256SUMS and report.json written")


def cmd_negatives(args: argparse.Namespace) -> None:
    from common import use_tower_budget
    from negatives import run as prepare_negatives

    use_tower_budget()  # MUSAN's archive alone is 11 GB
    print(json.dumps(prepare_negatives(args.out, args.jobs, args.threads, args.corpora, args.keep_downloads), indent=2))


def cmd_status(args: argparse.Namespace) -> None:
    for sub in ("venv", "downloads", "background", "references", "clips", "features"):
        print(f"{sub}: {folder_size(args.data / sub) / 1e6:.0f} MB")
    print(
        f"total: {folder_size(args.data) / 1e9:.2f} GB of {BUDGET_BYTES / 1e9:.0f} GB; "
        f"disk free: {shutil.disk_usage(args.data).free / 1e9:.1f} GB (kept free: {MIN_FREE_BYTES / 1e9:.0f} GB)"
    )
    manifest = args.data / "clips" / "manifest.json"
    if manifest.is_file():
        print(json.dumps(json.loads(manifest.read_text(encoding="utf-8"))["counts"], indent=2))


def parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    p.add_argument("--data", type=Path, default=DATA, help="data folder (default %(default)s)")
    sub = p.add_subparsers(dest="command", required=True)
    d = sub.add_parser("download", help="download and cut the open negatives")
    d.add_argument(
        "--sources",
        nargs="*",
        help="source ids (default: the first set; the larger FLEURS "
        "subsets fleurs-en-dev and fleurs-fr-test only when named)",
    )
    d.add_argument("--keep-archives", action="store_true", help="keep the archives once extracted")
    d.set_defaults(run=cmd_download)
    g = sub.add_parser("generate", help="synthesize positives and words close to « Jarvis »")
    g.add_argument("--positives", type=int, default=3000, help="positive clips (default %(default)s)")
    g.add_argument("--negatives", type=int, default=3000, help="close-word clips (default %(default)s)")
    g.add_argument("--pitches", type=int, default=2, help="clips per synthesis, at different pitches")
    g.add_argument("--engines", nargs="+", default=list(ENGINES), choices=ALL_ENGINES)
    g.add_argument("--references", type=int, default=24, help="downloaded speakers cloned by Pocket TTS")
    g.add_argument("--jobs", type=int, default=2, help="processes (default %(default)s)")
    g.add_argument("--threads", type=int, default=2, help="inference threads per process")
    g.add_argument("--seed", default="jarvis-wakeword-1")
    g.add_argument("--provider", choices=("cpu", "cuda"), default="cpu", help="cuda on an NVIDIA GPU (tower.py)")
    g.set_defaults(run=cmd_generate)
    f = sub.add_parser("features", help="augment the clips and compute openWakeWord features")
    f.add_argument("--rounds", type=int, default=1, help="augmented windows per clip")
    f.add_argument("--limit", type=int, help="first clips of each set only (a trial)")
    f.add_argument("--threads", type=int, default=2)
    f.add_argument("--seed-features", type=int, default=1)
    f.add_argument("--no-background", action="store_true", help="skip the background features")
    f.add_argument("--provider", choices=("cpu", "cuda"), default="cpu", help="cuda on an NVIDIA GPU (tower.py)")
    f.set_defaults(run=cmd_features)
    m = sub.add_parser("feature-models", help="build the melspectrogram and embedding models (ADR-0037)")
    m.add_argument("--weights", type=Path, required=True, help="Google's weights, from extract_google.py")
    m.set_defaults(run=cmd_feature_models)
    t = sub.add_parser("train", help="train the wake word classifier on CPU")
    t.add_argument("--steps", type=int, default=50_000, help="steps of the first sequence (default %(default)s)")
    t.add_argument("--threads", type=int, default=2)
    t.add_argument("--seed-train", type=int, default=1)
    t.add_argument("--device", choices=["auto", "cuda", "cpu"], default="cpu")
    t.add_argument("--max-negative-weight", type=float, default=MAX_NEGATIVE_WEIGHT)
    t.set_defaults(run=cmd_train)
    c = sub.add_parser("check", help="transcribe a sample per engine with Parakeet")
    c.add_argument("--per-engine", type=int, default=40)
    c.add_argument("--threads", type=int, default=2)
    c.set_defaults(run=cmd_check)
    pr = sub.add_parser("personal", help="cut, check and split a speaker's own recordings, then their features")
    pr.add_argument(
        "--recordings", type=Path, nargs="+", required=True, help="the kit's zip(s), one per person, or folders"
    )
    pr.add_argument("--rounds", type=int, default=10, help="augmented windows per training take")
    pr.add_argument("--threads", type=int, default=2)
    pr.add_argument("--seed-features", type=int, default=1)
    pr.set_defaults(run=cmd_personal)
    v = sub.add_parser("verifier", help="train the personal verifier on the speaker's takes")
    v.set_defaults(run=cmd_verifier)
    e = sub.add_parser("evaluate", help="recall and false wakes on the speaker's held-out takes and room hour")
    e.add_argument("--threads", type=int, default=2)
    e.set_defaults(run=cmd_evaluate)
    b = sub.add_parser("build", help="the whole training in one command (the tower): zips in, .onnx and report out")
    b.add_argument("--synthetic", type=Path, nargs="+", required=True, help="the synthetic zip(s) of JAR-124")
    b.add_argument(
        "--recordings", type=Path, nargs="+", required=True, help="the recording kit's zip(s), one per person"
    )
    b.add_argument("--out", type=Path, required=True, help="a new folder for the data, models and report")
    b.add_argument("--device", choices=["auto", "cuda", "cpu"], default="auto")
    b.add_argument("--steps", type=int, default=50_000, help="steps of the first sequence (default %(default)s)")
    b.add_argument("--rounds", type=int, default=10, help="augmented windows per real training take")
    b.add_argument("--threads", type=int, default=4)
    b.add_argument("--seed", type=int, default=1)
    b.add_argument("--max-negative-weight", type=float, default=MAX_NEGATIVE_WEIGHT)
    b.add_argument(
        "--negatives",
        type=Path,
        help="a folder for the real negatives (negatives.py): downloaded and turned into features the first "
        "time, with resume, then reused by every build",
    )
    b.add_argument("--jobs", type=int, default=4, help="processes for the features of the negatives and rounds")
    b.add_argument(
        "--synthetic-rounds",
        type=int,
        default=0,
        help="augmented windows to add per synthetic training clip (openWakeWord wants 20,000+ positives)",
    )
    b.set_defaults(run=cmd_build)
    n = sub.add_parser("negatives", help="download real speech, music and noise and compute their features")
    n.add_argument("--out", type=Path, required=True, help="the negatives folder (resumed when run again)")
    n.add_argument("--corpora", nargs="+", help="corpus ids of negatives.py (default: all)")
    n.add_argument("--jobs", type=int, default=4, help="feature processes")
    n.add_argument("--threads", type=int, default=1, help="inference threads per process")
    n.add_argument("--keep-downloads", action="store_true")
    n.set_defaults(run=cmd_negatives)
    s = sub.add_parser("status", help="sizes against the budget, and clip counts")
    s.set_defaults(run=cmd_status)
    return p


def main() -> int:
    args = parser().parse_args()
    try:
        args.run(args)
    except DataError as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
