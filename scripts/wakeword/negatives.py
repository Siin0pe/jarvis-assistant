"""Hours of real negatives for the wake word: speech, music and noise, as features (JAR-90).

The first tower run trained on about 9,400 windows of close words and 36,000 of background (3.4 h)
and woke 300 to 400 times an hour; openWakeWord trains on about 2,000 hours (its ACAV100M features,
which are CC BY-NC-SA and so not usable here). This module adds about 100 hours of read speech in
French and English, and MUSAN's music and noise, under licenses that allow commercial use, checked
at each source on 2026-12-06:

- `mls-fr`: Multilingual LibriSpeech, French, 2 train shards of 34 (Hugging Face parquet), about 63 h,
  CC BY 4.0 (openslr.org/94 and the dataset card);
- `librispeech-en`: LibriSpeech train-clean-100, 5 shards of 14 (Hugging Face parquet), about 36 h,
  CC BY 4.0 (openslr.org/12);
- `musan`: MUSAN's music and noise (openslr.org/17, one 11 GB archive), about 27 h, public domain or
  CC BY, per file.

Common Voice (CC0) is left out: since October 2025 it is only served by Mozilla Data Collective, after
an account and accepted terms, so no script can fetch it unattended. MUSAN's per-file `LICENSE` lists
also hold CC BY-ND files (32) and files with no license line (12): both are refused, and so is
CC BY-SA (282 music files), kept out to stay with licenses that ask only for attribution. MUSAN's
speech part (LibriVox and US government recordings, public domain) is not used: the read speech
above covers it. A speech utterance whose transcript holds « jarv » is left out.

Each part (a parquet shard, or a MUSAN folder) is downloaded (with resume: an HTTP range, and the
SHA-256 the source publishes, MD5 for MUSAN, which publishes only that), decoded, cut into its
openWakeWord features in `jobs` processes, then deleted. Under `<out>/<corpus>/`:

- `<part>.train.npy`: training windows (n, 16, 96) float16, one every 1.28 s, as openWakeWord's
  ACAV100M features (5.6 million windows for 2,000 h);
- `<part>.select.npy` and `<part>.test.npy`: the held-out speakers' (or files') vectors (n, 96) as one
  stream each, about 5 % and 10 %: `select` chooses the checkpoint, `test` measures the false wakes
  of the threshold table on hours the training never saw;
- `<part>.json`: hours, utterances and those left out; written last, it marks the part done, so a
  second run skips it.

`train.py` reads the folder (`Sets`, `negative_features`).
"""

from __future__ import annotations

import hashlib
import io
import json
import re
import tarfile
import time
from collections.abc import Iterator
from dataclasses import dataclass
from pathlib import Path

import numpy as np

from common import SAMPLE_RATE, DataError, resumable_download

WAKE_IN_TRANSCRIPT = re.compile(r"jarv", re.IGNORECASE)
"""An utterance whose transcript holds « jarv » (Jarvis, Jarvisse…) is not a negative."""
TRAIN_STEP = 16
"""A training window every 16 vectors (1.28 s), without overlap, as openWakeWord's ACAV100M features."""
HELD_OUT = (13, 39)
"""By the first byte of a speaker's SHA-256: under 13 (5 %) goes to `select`, under 39 (10 % more) to
`test`, the rest trains. No speaker straddles two of them."""
PIECE_SECONDS = 30
"""A long file (MUSAN music) is cut into pieces of 30 s before its features, to bound memory."""

MLS = (
    "https://huggingface.co/datasets/facebook/multilingual_librispeech/resolve/2e83e61823b4c47dcbcb1980bb88601274127609"
)
LIBRISPEECH = "https://huggingface.co/datasets/openslr/librispeech_asr/resolve/71cacbfb7e2354c4226d01e70d77d5fca3d04ba1"


@dataclass(frozen=True)
class Part:
    """One file of a corpus, with the size and digest its source publishes."""

    name: str
    url: str
    size: int
    digest: str
    algo: str = "sha256"


@dataclass(frozen=True)
class Corpus:
    id: str
    kind: str  # speech | music+noise
    lang: str
    license: str
    origin: str
    format: str  # parquet | musan
    parts: tuple[Part, ...]
    text: str = ""  # parquet: the transcript column
    speaker: str = ""  # parquet: the speaker column


def _mls(index: int, size: int, sha256: str) -> Part:
    name = f"train-{index:05d}-of-00034"
    return Part(name, f"{MLS}/french/{name}.parquet", size, sha256)


def _ls(index: int, size: int, sha256: str) -> Part:
    return Part(f"train.100-{index:04d}", f"{LIBRISPEECH}/clean/train.100/{index:04d}.parquet", size, sha256)


CORPORA: tuple[Corpus, ...] = (
    Corpus(
        id="mls-fr",
        kind="speech",
        lang="fr",
        license="CC-BY-4.0",
        origin="https://www.openslr.org/94/",
        format="parquet",
        parts=(
            _mls(0, 492_580_587, "847dc9774209a7bb656179703234431331178cc130b6475dd1b34f427c9b72df"),
            _mls(1, 501_551_146, "954d1b7dc065c87277e958a4f58c56f0cacafc4d249749fd53b6ffdc8b70e9f1"),
        ),
        text="transcript",
        speaker="speaker_id",
    ),
    Corpus(
        id="librispeech-en",
        kind="speech",
        lang="en",
        license="CC-BY-4.0",
        origin="https://www.openslr.org/12/",
        format="parquet",
        parts=(
            _ls(0, 469_629_285, "3098c6e44d1d49f8c62bd123775f1c492bda2cabd80f3ee70fe7800572371401"),
            _ls(1, 481_204_796, "011cb76e296b2650bab3ea54044c57d10293dadb05e9e96605b37c88e4bc89bd"),
            _ls(2, 462_830_007, "b836ad8f9b43b2d303d81bc91201d6b0b10806ee4407c4ab06af9ddfa963bb99"),
            _ls(3, 464_400_585, "f13450f202d20681ee89aab48a6b59f2dc36d5f7e1e9c36c59ba3cfae15d0049"),
            _ls(4, 486_747_029, "89d08c9934fd32dc97147f3177392c1e734bb5d13c60c967523d0ba05397c5f6"),
        ),
        text="text",
        speaker="speaker_id",
    ),
    Corpus(
        id="musan",
        kind="music+noise",
        lang="none",
        license="public domain or CC-BY, per file",
        origin="https://www.openslr.org/17/",
        format="musan",
        parts=(
            Part(
                "musan",
                "https://www.openslr.org/resources/17/musan.tar.gz",
                11_086_114_085,
                "0c472d4fc0c5141eca47ad1ffeb2a7df",
                "md5",
            ),
        ),
    ),
)


# --- MUSAN's licenses ------------------------------------------------------------------------------


def license_class(text: str) -> str:
    """NC, ND, BY-SA, PD, BY or ?? for a license statement (the most restrictive term wins)."""
    t = text.lower()
    if re.search(r"non-?commercial|by-nc|\bnc\b", t):
        return "NC"
    if re.search(r"no-?deriv|by-nd|\bnd\b", t):
        return "ND"
    if re.search(r"share ?-?alike|by-sa", t):
        return "BY-SA"
    if re.search(r"public domain|cc0", t):
        return "PD"
    if re.search(r"attribution|cc by", t):
        return "BY"
    return "??"


ALLOWED = {"PD", "BY"}


def musan_allowed(licenses: dict[str, str]) -> set[str]:
    """The MUSAN file ids (`music-fma-0001`) whose license is public domain or CC BY, from the text of
    each folder's `LICENSE` (folder → text). A folder file lists blocks separated by `===` lines, each
    naming its files and their license. A block that names files but no license takes the one of the
    file's header, a first block naming no file (`rfm`: « CC BY 3.0 », then its tracks); a folder
    whose file names no file at all (`free-sound`) gives its license to all its files. A file no
    block names is refused."""
    allowed: set[str] = set()
    for folder, text in licenses.items():
        blocks = re.split(r"\n=+\s*\n", text)
        named = [(re.findall(r"(?m)^\s*((?:music|noise)-[a-z-]+-\d{4})", b), b) for b in blocks]
        if not any(ids for ids, _ in named):
            if license_class(text) in ALLOWED:
                allowed.add(f"{folder}/*")
            continue
        header = "??" if named[0][0] else license_class(named[0][1])
        for ids, block in named:
            kind = license_class(block)
            if ids and (kind if kind != "??" else header) in ALLOWED:
                allowed.update(ids)
    return allowed


def musan_kept(member: str, allowed: set[str]) -> bool:
    """Whether `musan/<kind>/<folder>/<id>.wav` is in the allowed music or noise."""
    parts = Path(member).parts
    if len(parts) != 4 or parts[1] not in ("music", "noise") or not parts[3].endswith(".wav"):
        return False
    return Path(parts[3]).stem in allowed or f"{parts[2]}/*" in allowed


# --- items ----------------------------------------------------------------------------------------


def held_out_split(who: str) -> str:
    """`select`, `test` or `train`, by a hash of the speaker (or file)."""
    b = hashlib.sha256(who.encode()).digest()[0]
    return "select" if b < HELD_OUT[0] else "test" if b < HELD_OUT[1] else "train"


def parquet_items(path: Path, corpus: Corpus, counts: dict) -> Iterator[tuple[str, bytes]]:
    """(split, encoded audio) of each utterance of a shard, « Jarvis » ones left out."""
    import pyarrow.parquet as pq

    f = pq.ParquetFile(path)
    for g in range(f.num_row_groups):
        table = f.read_row_group(g, columns=["audio", corpus.text, corpus.speaker])
        for audio, text, who in zip(*(table.column(c).to_pylist() for c in table.column_names), strict=True):
            if WAKE_IN_TRANSCRIPT.search(text or ""):
                counts["left_out"] += 1
                continue
            yield held_out_split(f"{corpus.id}/{who}"), audio["bytes"]


def musan_licenses(archive: Path) -> dict[str, str]:
    """Each music and noise folder's `LICENSE` text: one pass over the archive."""
    out = {}
    with tarfile.open(archive, "r:gz") as tar:
        for m in tar:
            p = Path(m.name).parts
            if m.isfile() and len(p) == 4 and p[1] in ("music", "noise") and p[3] == "LICENSE":
                f = tar.extractfile(m)
                if f is None:
                    raise DataError(f"cannot read {m.name}")
                out[p[2]] = f.read().decode("utf-8", errors="replace")
    return out


def musan_items(archive: Path, allowed: set[str], counts: dict) -> Iterator[tuple[str, bytes]]:
    with tarfile.open(archive, "r:gz") as tar:
        for m in tar:
            if not m.isfile() or not m.name.endswith(".wav"):
                continue
            if not musan_kept(m.name, allowed):
                counts["left_out"] += 1
                continue
            f = tar.extractfile(m)
            if f is None:
                raise DataError(f"cannot read {m.name}")
            yield held_out_split(f"musan/{Path(m.name).stem}"), f.read()


# --- features, in worker processes ------------------------------------------------------------------

_FEATS = None


def _init(threads: int) -> None:
    global _FEATS
    from features import OwwFeatures

    _FEATS = OwwFeatures(threads)


def _features(item: tuple[str, bytes]) -> tuple[str, np.ndarray, float]:
    """(split, vectors (n, 96), seconds) of one encoded file."""
    import soundfile

    from common import to_mono_16k

    split, data = item
    samples, rate = soundfile.read(io.BytesIO(data), dtype="float32", always_2d=False)
    audio = to_mono_16k(samples, rate)
    step = PIECE_SECONDS * SAMPLE_RATE
    # A last piece under 1 s is dropped, as `sources.chunks` does: the mel model needs a full frame.
    starts = [i for i in range(0, len(audio), step) if len(audio) - i >= SAMPLE_RATE]
    pieces = [_FEATS.embeddings(audio[i : i + step]) for i in starts]
    pieces = [p for p in pieces if len(p)]
    vectors = np.concatenate(pieces) if pieces else np.zeros((0, 96), np.float32)
    return split, vectors.astype(np.float32), len(audio) / SAMPLE_RATE


def windows(vectors: np.ndarray) -> np.ndarray:
    """Training windows (n, 16, 96) float16 of one file's vectors, one every `TRAIN_STEP`."""
    from numpy.lib.stride_tricks import sliding_window_view

    from features import EMB, FRAMES

    if len(vectors) < FRAMES:
        return np.zeros((0, FRAMES, EMB), np.float16)
    return sliding_window_view(vectors, FRAMES, axis=0)[::TRAIN_STEP].transpose(0, 2, 1).astype(np.float16)


def write_part(out: Path, name: str, results: Iterator[tuple[str, np.ndarray, float]]) -> dict:
    """Gathers a part's features into its three files; returns their files, hours and windows."""
    from features import EMB, FRAMES

    train, streams = [], {"select": [], "test": []}
    seconds = {"train": 0.0, "select": 0.0, "test": 0.0}
    files = 0
    for split, vectors, s in results:
        files += 1
        seconds[split] += s
        if split == "train":
            train.append(windows(vectors))
        else:
            streams[split].append(vectors)
    out.mkdir(parents=True, exist_ok=True)
    arrays = {
        "train": np.concatenate(train) if train else np.zeros((0, FRAMES, EMB), np.float16),
        **{k: np.concatenate(v) if v else np.zeros((0, EMB), np.float32) for k, v in streams.items()},
    }
    for split, x in arrays.items():
        tmp = out / f"{name}.{split}.tmp.npy"
        np.save(tmp, x)
        tmp.replace(out / f"{name}.{split}.npy")
    return {
        "files": files,
        "hours": {k: round(v / 3600, 2) for k, v in seconds.items()},
        "train_windows": len(arrays["train"]),
    }


NEGATIVES_BUDGET_BYTES = 200_000_000_000
"""The data budget while the negatives are prepared: MUSAN's archive alone is 11 GB. As `tower.py`'s
budget; the 3 GB kept free on the disk (`common.MIN_FREE_BYTES`) still holds. A budget set in
`JARVIS_WAKEWORD_BUDGET_BYTES` wins."""


def raise_budget() -> None:
    import os

    import common

    if "JARVIS_WAKEWORD_BUDGET_BYTES" not in os.environ:
        common.BUDGET_BYTES = max(common.BUDGET_BYTES, NEGATIVES_BUDGET_BYTES)


def run(out: Path, jobs: int, threads: int, corpora: list[str] | None = None, keep: bool = False) -> dict:
    """Downloads and turns every part of the chosen corpora into features under `out`; parts already
    done are skipped. Returns the hours per corpus and split."""
    from multiprocessing import get_context

    chosen = [c for c in CORPORA if corpora is None or c.id in corpora]
    unknown = set(corpora or ()) - {c.id for c in CORPORA}
    if unknown:
        raise DataError(f"unknown corpora: {sorted(unknown)}")
    raise_budget()
    report: dict = {}
    with get_context("spawn").Pool(jobs, initializer=_init, initargs=(threads,)) as pool:
        for corpus in chosen:
            for part in corpus.parts:
                done = out / corpus.id / f"{part.name}.json"
                if done.is_file():
                    record = json.loads(done.read_text(encoding="utf-8"))
                else:
                    record = fetch_part(out, corpus, part, pool, keep)
                total = report.setdefault(corpus.id, {"train": 0.0, "select": 0.0, "test": 0.0})
                for k, h in record["hours"].items():
                    total[k] = round(total[k] + h, 2)
                print(f"  {corpus.id}/{part.name}: {record['hours']}", flush=True)
    return report


def fetch_part(out: Path, corpus: Corpus, part: Part, pool, keep: bool) -> dict:
    downloads = out / "downloads"
    print(f"  {corpus.id}/{part.name}: {part.size / 1e9:.1f} GB", flush=True)
    path = resumable_download(part.url, downloads / Path(part.url).name, part.size, part.digest, out, part.algo)
    counts = {"left_out": 0}
    t0, cpu = time.time(), time.process_time()
    if corpus.format == "parquet":
        items = parquet_items(path, corpus, counts)
    else:
        allowed = musan_allowed(musan_licenses(path))
        if not allowed:
            raise DataError(f"{path}: no MUSAN file under an allowed license: its LICENSE files changed?")
        items = musan_items(path, allowed, counts)
    record = {
        "corpus": corpus.id,
        "kind": corpus.kind,
        "lang": corpus.lang,
        "license": corpus.license,
        "origin": corpus.origin,
        "url": part.url,
        part.algo: part.digest,
    }
    results = pool.imap_unordered(_features, items, chunksize=4)
    record |= write_part(out / corpus.id, part.name, results)
    record["left_out"] = counts["left_out"]  # counted while the items were read
    record["wall_seconds"] = round(time.time() - t0, 1)
    record["main_cpu_seconds"] = round(time.process_time() - cpu, 1)
    # Written last: it marks the part done.
    (out / corpus.id / f"{part.name}.json").write_text(json.dumps(record, indent=2) + "\n", encoding="utf-8")
    if not keep:
        path.unlink()
    return record
