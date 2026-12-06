"""One command for the human's NVIDIA tower: the synthetic wake word set, on the GPU (JAR-124).

    python scripts/wakeword/tower.py [--positives 12000] [--negatives 12000] [--provider auto]

Run by `tower.sh` (Linux) or `tower.ps1` (Windows), which create the environment first. Under
`--root` (default `~/jarvis-wakeword`), in order:

1. `models/`, `voices/`: the voices, feature models, Parakeet and Silero VAD, checked by SHA-256
   (`models.lock`, and `EXTRA_ASSETS` for the two the lock does not hold);
2. a probe: one sentence per engine on the CPU and on CUDA, sherpa-onnx's stderr read for its
   « Fallback to cpu », and the feature models' sessions checked to run on CUDA;
3. `data/`: `wakeword.py download` (every source), `generate` and `features`, as on the reference
   machine (same voices, held-out voices, filters and `metadata.jsonl`), each resumed if cut;
4. `jarvis-wakeword-synthetic.zip`: `data/` without its downloads, the input of JAR-90's
   `wakeword.py build --synthetic`; `jarvis-wakeword-features.zip`: only the features and the
   clips' metadata, to send when the audio is too heavy; `tower-report.json`: times and volumes.
"""

from __future__ import annotations

import argparse
import json
import os
import platform
import shutil
import subprocess
import sys
import tarfile
import tempfile
import time
import zipfile
from pathlib import Path

import tomllib

HERE = Path(__file__).resolve().parent
REPO = HERE.parent.parent

LOCKED_MODELS = {
    "pocket-tts-int8": "pocket-tts-int8",
    "supertonic-3-int8": "sherpa-onnx-supertonic-3-tts-int8-2026-05-11",
    "vits-coqui-fr-css10": "vits-coqui-fr-css10",
    "jarvis-wakeword-features": "jarvis-wakeword-features",
    "parakeet-tdt-0.6b-v3-int8": "parakeet-tdt-0.6b-v3-int8",
    "silero-vad-v6": "silero-vad-v6",
}
"""`models.lock` ids to install, and the folder each script reads them from (`voices.py`, `features.py`,
`personal.py`)."""

KYUTAI_VOICES = "https://huggingface.co/kyutai/tts-voices/resolve/323332d33f997de8394f24a193e1a76df720e01a"
EXTRA_ASSETS = [
    # (folder under the root, file name, url, size, sha256, archive)
    (
        "models/vits-ljs",
        "vits-ljs.tar.bz2",
        "https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/vits-ljs.tar.bz2",
        109_037_061,
        "78f7df445fcd42d1dd6df2c78c66c2c2fee8b7abecc6ae255a5950097a6558bc",
        True,
    ),
    (
        "voices",
        "en-alba.wav",
        f"{KYUTAI_VOICES}/alba-mackenna/casual.wav",
        958_542,
        "46264e83cb99115c3d210260e029117566d9c64f20266d10daa78107759ede3e",
        False,
    ),
    (
        "voices",
        "en-marius.wav",
        f"{KYUTAI_VOICES}/voice-donations/Selfie.wav",
        480_044,
        "076968c3122520f3412eb7090e8c1c3f75fe57be1e24a2f96465583d84c71e16",
        False,
    ),
    (
        "voices",
        "fr-estelle.wav",
        f"{KYUTAI_VOICES}/unmute-prod-website/developpeuse-3.wav",
        1_282_324,
        "d14dc373ead723bc818d8970d271b876aa02833673cabd97aea859444a8cdc3a",
        False,
    ),
]
"""Assets `models.lock` does not hold: VITS LJSpeech of the TTS bench (JAR-86; its weights state no
license, ADR-0032) and the bench's Pocket TTS references, byte for byte the files of the bench
(`voices/SOURCES.md`, same SHA-256)."""

BUDGET_BYTES = 200_000_000_000
"""The tower's data folder budget, in place of the reference machine's 2 GB: `common.TOWER_BUDGET_BYTES`,
repeated here because `common` reads the budget's variable when imported, after `main` sets it."""

PROBE_TEXTS = {
    "coqui": ("Dis Jarvisse.", "fr"),
    "ljs": ("Hey Jarvis.", "en"),
    "supertonic": ("Hey Jarvis.", "en"),
    "pocket": ("Hey Jarvis.", "en"),
}

SYNTHETIC_ZIP = "jarvis-wakeword-synthetic.zip"
FEATURES_ZIP = "jarvis-wakeword-features.zip"
REPORT = "tower-report.json"


def paths(root: Path) -> dict[str, Path]:
    return {"models": root / "models", "voices": root / "voices", "data": root / "data"}


def environment(root: Path) -> dict[str, str]:
    """The variables the data scripts read their folders and budget from."""
    p = paths(root)
    return {
        **os.environ,
        "JARVIS_WAKEWORD_DATA": str(p["data"]),
        "JARVIS_BENCH_MODELS": str(p["models"]),
        "JARVIS_BENCH_VOICES": str(p["voices"]),
        "JARVIS_WAKEWORD_BUDGET_BYTES": str(BUDGET_BYTES),
        "PYTHONUTF8": "1",
    }


def unpack(archive: Path, dest: Path) -> None:
    """Extracts a .tar.bz2 into `dest`; an archive holding one folder gives that folder's content."""
    from common import DataError

    with tempfile.TemporaryDirectory(dir=dest.parent) as tmp, tarfile.open(archive, "r:bz2") as tar:
        if hasattr(tarfile, "data_filter"):  # Python 3.11.4 and later
            tar.extractall(tmp, filter="data")
        else:  # the archive is checked by SHA-256; still refuse a name that leaves the folder
            for m in tar.getmembers():
                if m.name.startswith(("/", "\\")) or ".." in Path(m.name).parts or m.issym() or m.islnk():
                    raise DataError(f"{archive}: unsafe member {m.name}")
            tar.extractall(tmp)
        entries = list(Path(tmp).iterdir())
        top = entries[0] if len(entries) == 1 and entries[0].is_dir() else Path(tmp)
        if dest.exists():
            shutil.rmtree(dest)
        shutil.move(str(top), str(dest))


def install(root: Path) -> None:
    """Downloads and checks every model and reference; a folder already installed is kept."""
    from common import DataError, download

    lock = tomllib.loads((REPO / "models.lock").read_text(encoding="utf-8"))
    by_id = {m["id"]: m for m in lock["models"]}
    jobs = []
    for model_id, folder in LOCKED_MODELS.items():
        for f in by_id[model_id]["files"]:
            archive = f.get("unpack") == "tar_bz2"
            jobs.append((f"models/{folder}", f["name"], f["url"], f["size"], f["sha256"], archive))
    jobs += EXTRA_ASSETS
    for folder, name, url, size, sha256, archive in jobs:
        dest = root / folder
        done = root / folder.split("/")[0] / f".installed-{dest.name}" if archive else dest / name
        if archive and dest.is_dir() and done.is_file() and done.read_text(encoding="utf-8") == sha256:
            continue
        print(f"  {folder}/{name}", flush=True)
        target = dest / name if not archive else root / "downloads" / name
        try:
            download(url, target, size, sha256, root)
        except (OSError, DataError) as error:  # urllib's errors are OSErrors
            raise DataError(f"{url}: {error}; or copy the file to {target} (SHA-256 {sha256})") from error
        if not archive:
            continue
        dest.parent.mkdir(parents=True, exist_ok=True)
        unpack(target, dest)
        done.write_text(sha256, encoding="utf-8")
        target.unlink()


def probe(provider: str) -> dict[str, float]:
    """Seconds of one sentence per engine on `provider`, after a first call that loads the model."""
    from gpu import prepare
    from voices import Engines, Voice
    from wakeword import BENCH_REFERENCES, VOICES_DIR, prepare_reference

    prepare(provider)
    engines = Engines(2, provider=provider)
    file = BENCH_REFERENCES["alba"][0]
    ref = prepare_reference(VOICES_DIR / file, Path(tempfile.mkdtemp()) / file)
    seconds = {}
    for engine, (text, lang) in PROBE_TEXTS.items():
        v = Voice(engine, f"probe-{engine}", (lang,), reference=ref if engine == "pocket" else None)
        engines.say(v, text, lang, 1.0)
        t0 = time.perf_counter()
        engines.say(v, text, lang, 1.0)
        seconds[v.engine] = round(time.perf_counter() - t0, 3)
    return seconds


def run_probe(root: Path, provider: str, python: str) -> tuple[dict | None, str]:
    """`probe` in a child process: (seconds per engine, None when it failed or fell back; its stderr)."""
    from gpu import fell_back

    child = subprocess.run(
        [python, str(Path(__file__)), "--root", str(root), "--probe", provider],
        env=environment(root),
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    lines = child.stdout.strip().splitlines()
    if child.returncode != 0 or fell_back(child.stderr) or not lines:
        return None, child.stderr or f"exit {child.returncode}"
    try:
        return json.loads(lines[-1]), child.stderr
    except json.JSONDecodeError:
        return None, child.stderr or f"exit {child.returncode}, stdout {lines[-1]!r}"


def features_on_cuda(root: Path) -> str | None:
    """None when both feature models run on CUDA, else onnxruntime's reason."""
    child = subprocess.run(
        [sys.executable, "-c", "from features import OwwFeatures; OwwFeatures(1, provider='cuda')"],
        cwd=HERE,
        env=environment(root),
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
    )
    if child.returncode == 0:
        return None
    lines = child.stderr.strip().splitlines()
    return lines[-1] if lines else f"exit {child.returncode}"


def gpu_name() -> str:
    smi = shutil.which("nvidia-smi")
    if smi is None:
        return "no nvidia-smi"
    out = subprocess.run(
        [smi, "--query-gpu=name,driver_version,memory.total", "--format=csv,noheader"],
        capture_output=True,
        text=True,
    )
    return out.stdout.strip() or out.stderr.strip()


def step(root: Path, report: dict, name: str, *args: str, python: str = sys.executable, strict: bool = False) -> bool:
    """Runs `wakeword.py <args>` with the tower's folders; its time goes in the report.

    Its stderr goes to `logs/<name>.log`, read as it comes: sherpa-onnx's workers log there when CUDA
    does not start for them (a probe passing in one process does not prove it for four). Returns
    whether one fell back to the CPU; with `strict`, the step is stopped at once instead."""
    from common import DataError
    from gpu import fell_back

    print(f"== {name}", flush=True)
    log = root / "logs" / f"{name}.log"
    log.parent.mkdir(parents=True, exist_ok=True)
    t0 = time.time()
    fallback = False
    tail: list[str] = []
    cmd = [python, str(HERE / "wakeword.py"), *args]
    with (
        log.open("w", encoding="utf-8") as out,
        subprocess.Popen(
            cmd, env=environment(root), stderr=subprocess.PIPE, text=True, encoding="utf-8", errors="replace"
        ) as child,
    ):
        for line in child.stderr:
            out.write(line)
            tail = [*tail[-29:], line.rstrip()]
            if fell_back(line):
                fallback = True
                if strict:
                    child.terminate()
                    raise DataError(f"{name}: a process fell back to the CPU, see {log}")
    if child.returncode != 0:
        print("\n".join(tail), file=sys.stderr)
        raise DataError(f"{name} failed ({child.returncode}), log in {log}; run the same command again to resume")
    report["seconds"][name] = round(time.time() - t0, 1)
    write_report(root, report)
    return fallback


def write_zip(dest: Path, base: Path, files: list[Path]) -> None:
    """A zip of `files`, named relative to `base`, renamed into place only once complete."""
    tmp = dest.with_suffix(".zip.part")
    with zipfile.ZipFile(tmp, "w", zipfile.ZIP_STORED, allowZip64=True) as z:
        for f in files:
            z.write(f, f.relative_to(base).as_posix())
    tmp.replace(dest)


def package(root: Path, report: dict) -> None:
    data = paths(root)["data"]
    kept = [
        f
        for sub in ("background", "references", "clips", "features")
        for f in sorted((data / sub).rglob("*"))
        if f.is_file() and f.name != "pending.jsonl"
    ]
    shutil.copy(root / REPORT, data / REPORT)
    kept.append(data / REPORT)
    write_zip(root / SYNTHETIC_ZIP, data, kept)
    light = [f for f in kept if f.parent.name == "features" or f.suffix in (".json", ".jsonl")]
    write_zip(root / FEATURES_ZIP, data, light)
    report["bytes"] = {name: (root / name).stat().st_size for name in (SYNTHETIC_ZIP, FEATURES_ZIP)}


def write_report(root: Path, report: dict) -> None:
    (root / REPORT).write_text(json.dumps(report, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def choose(root: Path, asked: str, report: dict, python: str) -> str:
    """The provider of the synthesis: CUDA when it works, and when `auto`, only if it is not slower."""
    from common import DataError  # imported once main() has set the tower's budget

    if asked == "cpu":
        return "cpu"
    cpu = run_probe(root, "cpu", python)[0] if asked == "auto" else None
    cuda, err = run_probe(root, "cuda", python)
    report["probe_seconds"] = {"cpu": cpu, "cuda": cuda}
    if asked == "cuda" and cuda is None:
        raise DataError(f"CUDA does not run sherpa-onnx here:\n{err[-2000:]}")
    if cuda is None:
        print(f"warning: CUDA failed, synthesis on the CPU\n{err[-1000:]}", file=sys.stderr)
        return "cpu"
    if asked == "auto" and cpu is not None and sum(cuda.values()) > sum(cpu.values()):
        print("warning: one synthesis is slower on CUDA than on the CPU here: synthesis on the CPU", file=sys.stderr)
        return "cpu"
    return "cuda"


def main_run(args: argparse.Namespace) -> None:
    from common import DataError

    root = args.root
    root.mkdir(parents=True, exist_ok=True)
    report: dict = {
        "system": platform.platform(),
        "python": platform.python_version(),
        "gpu": gpu_name(),
        "positives": args.positives,
        "negatives": args.negatives,
        "seconds": {},
    }
    t0 = time.time()
    print("== models", flush=True)
    install(root)
    report["seconds"]["models"] = round(time.time() - t0, 1)
    if args.install_only:  # `wakeword.py build` needs the environment and models (Silero VAD, Parakeet) only
        print(f"Installed: {root / 'models'}")
        return
    from sources import SOURCES

    step(root, report, "download", "download", "--sources", *(args.sources or [s.id for s in SOURCES]))
    tts = args.tts_python or sys.executable
    provider = choose(root, args.provider, report, tts)
    reason = features_on_cuda(root) if args.provider != "cpu" else "cpu asked"
    feature_provider = "cuda" if reason is None else "cpu"
    if reason is not None and args.provider == "cuda":
        raise DataError(f"the feature models do not run on CUDA: {reason}")
    jobs = args.jobs or (4 if provider == "cuda" else max(1, (os.cpu_count() or 2) // 2))
    report["providers"] = {"generate": provider, "features": feature_provider, "features_cuda_error": reason}
    report["jobs"] = jobs
    print(f"   synthesis on {provider} ({jobs} processes), features on {feature_provider}", flush=True)
    write_report(root, report)
    fallback = step(
        root,
        report,
        "generate",
        "generate",
        "--positives",
        str(args.positives),
        "--negatives",
        str(args.negatives),
        "--jobs",
        str(jobs),
        "--threads",
        "2",
        "--provider",
        provider,
        python=tts,
        strict=provider == "cuda" and args.provider == "cuda",
    )
    if provider == "cuda" and fallback:
        print("warning: a synthesis process fell back to the CPU (logs/generate.log)", file=sys.stderr)
        report["providers"]["generate_fell_back"] = True
        write_report(root, report)
    step(root, report, "features", "features", "--rounds", str(args.rounds), "--provider", feature_provider)
    manifest = json.loads((paths(root)["data"] / "clips" / "manifest.json").read_text(encoding="utf-8"))
    report["counts"] = manifest["counts"]
    report["audio_seconds"] = manifest["seconds"]
    report["seconds"]["total"] = round(time.time() - t0, 1)
    write_report(root, report)
    print("== zip", flush=True)
    package(root, report)
    write_report(root, report)
    print(json.dumps(report, indent=2, ensure_ascii=False))
    print(f"\nDone: {root / SYNTHETIC_ZIP}")


def parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    p.add_argument("--root", type=Path, default=Path("~/jarvis-wakeword").expanduser())
    p.add_argument("--positives", type=int, default=12_000, help="« Jarvis » clips (default %(default)s)")
    p.add_argument("--negatives", type=int, default=12_000, help="close-word clips (default %(default)s)")
    p.add_argument("--provider", choices=("auto", "cuda", "cpu"), default="auto")
    p.add_argument("--jobs", type=int, help="synthesis processes (default 4 on CUDA, half the cores on the CPU)")
    p.add_argument("--rounds", type=int, default=1, help="augmented windows per clip")
    p.add_argument("--sources", nargs="+", help="negative sources to download (default: all of sources.py)")
    p.add_argument(
        "--tts-python",
        help="the Python of the synthesis (tower.ps1: a CUDA 12 environment of its own; default this one)",
    )
    p.add_argument(
        "--install-only",
        action="store_true",
        help="install the environment and the models (Silero VAD v6, Parakeet, feature models), then stop: "
        "what `wakeword.py build` needs",
    )
    p.add_argument("--probe", choices=("cpu", "cuda"), help=argparse.SUPPRESS)  # internal: one child's probe
    return p


def main() -> int:
    args = parser().parse_args()
    args.root = args.root.expanduser().resolve()
    os.environ.update(environment(args.root))
    from common import DataError

    if args.probe:
        print(json.dumps(probe(args.probe)))
        return 0
    try:
        main_run(args)
    except DataError as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
