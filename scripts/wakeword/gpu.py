"""The CUDA provider of sherpa-onnx and onnxruntime, for the human's NVIDIA tower (JAR-124).

Neither wheel ships CUDA itself: the CUDA and cuDNN libraries come from NVIDIA's pip packages
(`nvidia-*`, `requirements-tower-*.txt`), which install them under `site-packages/nvidia/`, a folder
no loader searches. `preload` loads them by their full path before a session starts: a library
already loaded is found again by its name (its soname on Linux, its base name on Windows), so the
CUDA provider of either runtime finds them.

sherpa-onnx never fails when CUDA does not start: it logs « Fallback to cpu » on stderr and runs on
the CPU (`sherpa-onnx/csrc/session.cc`, v2.0.3). `fell_back` reads that line, so a probe proves the
GPU is used before a long run starts.
"""

from __future__ import annotations

import ctypes
import os
import re
import sysconfig
from pathlib import Path

ONNXRUNTIME = {"cpu": "CPUExecutionProvider", "cuda": "CUDAExecutionProvider"}
"""onnxruntime's name of each provider: `cpu` on the reference machine, `cuda` on the tower."""

FALLBACK = re.compile(r"fallback to cpu|cuda provider is disabled", re.IGNORECASE)
"""sherpa-onnx's messages when CUDA does not start (session.cc, v2.0.3)."""


def fell_back(stderr: str) -> bool:
    """Whether sherpa-onnx's stderr says it ran on the CPU instead of CUDA."""
    return bool(FALLBACK.search(stderr))


NEEDED = ("cudart", "cublas", "cufft", "curand", "cudnn", "nvrtc", "nvjitlink")
"""Library name prefixes the CUDA providers of onnxruntime need (its CUDA EP requirements); torch's
other packages (NCCL, cuSPARSE, cuSOLVER…) share the folder and are left alone."""


def nvidia_libraries(site: Path, windows: bool) -> list[Path]:
    """The CUDA and cuDNN libraries of NVIDIA's pip packages under `site`, in name order."""
    root = site / "nvidia"
    if not root.is_dir():
        return []
    pattern = "*.dll" if windows else "*.so*"
    return sorted(
        p for p in root.rglob(pattern) if p.is_file() and p.name.lower().removeprefix("lib").startswith(NEEDED)
    )


def prepare(provider: str) -> None:
    """Makes CUDA's libraries findable before the first session of `provider`: call it first."""
    if provider == "cuda":
        preload()


def preload(site: Path | None = None) -> None:
    """Loads NVIDIA's pip libraries, in any order their dependencies allow.

    A library whose dependency is not loaded yet fails and is tried again in the next pass; the
    passes stop when one loads nothing more. A library that never loads is left to the provider,
    which names it in its own error.
    """
    if site is None:
        site = Path(sysconfig.get_paths()["purelib"])
    windows = os.name == "nt"
    todo = nvidia_libraries(site, windows)
    if windows:
        for folder in {p.parent for p in todo}:
            os.add_dll_directory(str(folder))
    while todo:
        left = []
        for path in todo:
            try:
                if windows:
                    ctypes.WinDLL(str(path))
                else:
                    ctypes.CDLL(str(path), mode=ctypes.RTLD_GLOBAL)
            except OSError:
                left.append(path)
        if len(left) == len(todo):
            break
        todo = left


def check_session(session, provider: str, name: str) -> None:
    """Refuses a session that runs elsewhere than asked: onnxruntime falls back to the CPU with only a
    warning when the CUDA provider fails to load (`InferenceSession`, onnxruntime 1.32)."""
    from common import DataError

    used = session.get_providers()[0]
    if used != ONNXRUNTIME[provider]:
        raise DataError(f"{name}: runs on {used}, {provider} asked (CUDA or cuDNN missing?)")
