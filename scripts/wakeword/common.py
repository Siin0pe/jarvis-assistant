"""Paths, audio files and downloads shared by the wake word data scripts (JAR-89).

Nothing here writes into the repository: every file goes under the data
folder (`JARVIS_WAKEWORD_DATA`, default `~/.local/share/jarvis-bench/wakeword`).
"""

from __future__ import annotations

import hashlib
import io
import json
import os
import shutil
import tempfile
import urllib.request
import wave
from pathlib import Path

import numpy as np

SAMPLE_RATE = 16_000
"""openWakeWord's features read 16 kHz mono audio."""

DATA = Path(os.environ.get("JARVIS_WAKEWORD_DATA", "~/.local/share/jarvis-bench/wakeword")).expanduser()
"""Data folder: downloads, clips and features. Never inside the repository."""

MODELS = Path(os.environ.get("JARVIS_BENCH_MODELS", "~/.local/share/jarvis-bench/models")).expanduser()
"""Models installed from `models.lock` (and the benches' voices)."""

BUDGET_BYTES = int(os.environ.get("JARVIS_WAKEWORD_BUDGET_BYTES", "2000000000"))
"""The data folder may hold 2 GB at most (decided for JAR-89: the disk is shared and nearly full).
The human's tower, which has room, raises it (`tower.py`, JAR-124)."""

TOWER_BUDGET_BYTES = 200_000_000_000
"""The tower's data budget (`tower.py`, `wakeword.py build` and `negatives`): MUSAN's archive alone is
11 GB. The 3 GB kept free on the disk still holds."""


def use_tower_budget() -> None:
    """Raises the budget to the tower's, unless `JARVIS_WAKEWORD_BUDGET_BYTES` sets one."""
    global BUDGET_BYTES
    if "JARVIS_WAKEWORD_BUDGET_BYTES" not in os.environ:
        BUDGET_BYTES = max(BUDGET_BYTES, TOWER_BUDGET_BYTES)


MIN_FREE_BYTES = 3_000_000_000
"""A download that would leave less than 3 GB free on the disk is refused (the workers' brief)."""

USER_AGENT = "jarvis-wakeword-data/1"
"""A generic client name: no personal detail goes to a server."""

TIMEOUT_SECONDS = 60
"""Socket timeout of a download, for the connection and for each read: urllib has no separate
connection timeout. This is a development script, not Jarvis's model downloader (whose 30 s to
connect and 60 s without a byte come from JAR-82): 60 s is that downloader's longest wait."""


class DataError(Exception):
    """A download, a checksum or a disk limit failed: the step stops."""


def folder_size(path: Path) -> int:
    """Bytes held by the files under `path` (0 if it does not exist)."""
    if not path.exists():
        return 0
    return sum(f.stat().st_size for f in path.rglob("*") if f.is_file() and not f.is_symlink())


def check_room(needed: int, data: Path, *, free: int | None = None, used: int | None = None) -> None:
    """Refuses to write `needed` more bytes when the disk or the budget would run out.

    `free` and `used` default to the disk's free space and the data folder's size;
    tests give them.
    """
    if free is None:
        probe = data
        while not probe.exists():
            probe = probe.parent
        free = shutil.disk_usage(probe).free
    if used is None:
        used = folder_size(data)
    if free - needed < MIN_FREE_BYTES:
        raise DataError(
            f"{needed / 1e6:.0f} MB would leave {(free - needed) / 1e9:.1f} GB free on the disk, "
            f"under the {MIN_FREE_BYTES / 1e9:.0f} GB kept free"
        )
    if used + needed > BUDGET_BYTES:
        raise DataError(
            f"{needed / 1e6:.0f} MB would bring the data folder to {(used + needed) / 1e9:.2f} GB, "
            f"over its {BUDGET_BYTES / 1e9:.0f} GB budget"
        )


def sha256_file(path: Path) -> str:
    """SHA-256 of a file, read by blocks."""
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def download(url: str, dest: Path, size: int, sha256: str, data: Path) -> Path:
    """Downloads `url` to `dest`, checked by size and SHA-256.

    A file already there with the right hash is kept. The bytes go to a
    temporary file next to `dest`, renamed only once checked, so a cut
    download never looks finished.
    """
    if dest.is_file() and dest.stat().st_size == size and sha256_file(dest) == sha256:
        return dest
    check_room(size, data)
    dest.parent.mkdir(parents=True, exist_ok=True)
    request = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    digest = hashlib.sha256()
    received = 0
    with tempfile.NamedTemporaryFile(dir=dest.parent, prefix=dest.name, suffix=".part", delete=False) as tmp:
        tmp_path = Path(tmp.name)
        try:
            with urllib.request.urlopen(request, timeout=TIMEOUT_SECONDS) as response:
                for block in iter(lambda: response.read(1 << 20), b""):
                    received += len(block)
                    if received > size:
                        raise DataError(f"{url}: more than the {size} bytes expected")
                    digest.update(block)
                    tmp.write(block)
            tmp.flush()
            os.fsync(tmp.fileno())
        except BaseException:
            tmp_path.unlink(missing_ok=True)
            raise
    if received != size or digest.hexdigest() != sha256:
        tmp_path.unlink(missing_ok=True)
        raise DataError(f"{url}: got {received} bytes with SHA-256 {digest.hexdigest()}, expected {size} and {sha256}")
    tmp_path.replace(dest)
    return dest


def resumable_download(url: str, dest: Path, size: int, digest: str, data: Path, algo: str = "sha256") -> Path:
    """Downloads a large file to `dest`, resuming a cut download, checked by size and `algo` digest.

    The bytes go to `dest` + `.part`; a run that stops keeps it, and the next asks the server for the
    rest (an HTTP range). A server that answers with the whole file instead restarts it. The digest is
    the source's own (SHA-256, or MD5 where the source publishes only that); the file takes its name
    only once checked.
    """
    if dest.is_file() and dest.stat().st_size == size:
        return dest  # checked before it was renamed
    part = dest.with_name(dest.name + ".part")
    have = part.stat().st_size if part.is_file() else 0
    if have > size:
        part.unlink()
        have = 0
    if have < size:  # a complete `.part` (stopped while hashed) is only checked: a range past its end is a 416
        check_room(size - have, data)
        dest.parent.mkdir(parents=True, exist_ok=True)
        headers = {"User-Agent": USER_AGENT} | ({"Range": f"bytes={have}-"} if have else {})
        request = urllib.request.Request(url, headers=headers)
        with urllib.request.urlopen(request, timeout=TIMEOUT_SECONDS) as response:
            if have and response.status != 206:
                have = 0  # the server ignored the range: start again
            with part.open("ab" if have else "wb") as f:
                for block in iter(lambda: response.read(1 << 20), b""):
                    have += len(block)
                    if have > size:
                        raise DataError(f"{url}: more than the {size} bytes expected")
                    f.write(block)
                f.flush()
                os.fsync(f.fileno())
        if have < size:  # the server closed early: http.client returns b"" without an error
            raise DataError(f"{url}: cut at {have} of {size} bytes; run again to resume from {part.name}")
    with part.open("rb") as f:
        got = hashlib.file_digest(f, algo).hexdigest()
    if got != digest:
        part.unlink(missing_ok=True)
        raise DataError(f"{url}: got {have} bytes with {algo} {got}, expected {size} and {digest}")
    part.replace(dest)
    return dest


def to_mono_16k(samples: np.ndarray, rate: int) -> np.ndarray:
    """Float samples (any channels) to 16 kHz mono float32."""
    from math import gcd

    from scipy.signal import resample_poly

    x = np.asarray(samples, dtype=np.float32)
    if x.ndim == 2:
        x = x.mean(axis=1)
    if rate != SAMPLE_RATE:
        g = gcd(rate, SAMPLE_RATE)
        x = resample_poly(x, SAMPLE_RATE // g, rate // g).astype(np.float32)
    return x


def decode(data: bytes) -> np.ndarray:
    """FLAC, Ogg Vorbis, MP3 or WAV bytes, any rate, to 16 kHz mono float32 (libsndfile, LGPL)."""
    import soundfile

    samples, rate = soundfile.read(io.BytesIO(data), dtype="float32", always_2d=False)
    return to_mono_16k(samples, rate)


def read_jsonl(path: Path) -> list[dict]:
    """The rows of a JSON Lines file; none when it does not exist."""
    if not path.exists():
        return []
    return [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines() if line]


def read_wav(path: Path) -> np.ndarray:
    """A 16 kHz mono 16-bit WAV file as float32 in [-1, 1]."""
    with wave.open(str(path), "rb") as w:
        if w.getframerate() != SAMPLE_RATE or w.getnchannels() != 1 or w.getsampwidth() != 2:
            raise DataError(f"{path}: expected 16 kHz mono 16-bit")
        return np.frombuffer(w.readframes(w.getnframes()), "<i2").astype(np.float32) / 32768


def write_wav(path: Path, samples: np.ndarray) -> None:
    """Writes float samples in [-1, 1] as a 16 kHz mono 16-bit WAV file."""
    path.parent.mkdir(parents=True, exist_ok=True)
    pcm = (np.clip(samples, -1.0, 1.0) * 32767).astype("<i2")
    with wave.open(str(path), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(SAMPLE_RATE)
        w.writeframes(pcm.tobytes())
