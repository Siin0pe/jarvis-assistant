"""Noise, reverberation and placement of a clip in openWakeWord's window (JAR-89).

Follows openWakeWord's `augment_clips` (openwakeword/data.py, main branch read
2026-12-06): the clip ends 0 to 200 ms before the window's end, then, each
with its own probability, distortion (0.25), reverberation (0.5), colored
noise at 10 to 30 dB SNR (0.25), background audio at -10 to 15 dB SNR
(0.75) and a gain of -18 to 0 dB. Its parametric equalizer and band-stop
filter are left out; its pitch shift is done at generation (`generate.py`).

The room impulse responses are synthetic: the MIT survey that openWakeWord
uses states no license, so it is not downloaded.
"""

from __future__ import annotations

import wave
from pathlib import Path

import numpy as np
from scipy.signal import oaconvolve

from common import SAMPLE_RATE, read_wav

P_DISTORTION, P_RIR, P_COLORED, P_BACKGROUND = 0.25, 0.5, 0.25, 0.75
COLORED_SNR_DB = (10.0, 30.0)
BACKGROUND_SNR_DB = (-10.0, 15.0)
GAIN_DB = (-18.0, 0.0)
TAIL_SECONDS = (0.0, 0.2)


def synthetic_rir(rng: np.random.Generator) -> np.ndarray:
    """A room: direct path, a few early reflections, an exponential tail of RT60 0.15 to 0.8 s.

    Ported from Kobi's `bench/wake/train_oww.py` (Apache-2.0, same author).
    """
    rt60 = rng.uniform(0.15, 0.8)
    n = int(rt60 * SAMPLE_RATE)
    t = np.arange(n) / SAMPLE_RATE
    rir = rng.standard_normal(n) * np.exp(-6.9 * t / rt60) * rng.uniform(0.05, 0.25)
    rir[: rng.integers(SAMPLE_RATE // 500, SAMPLE_RATE // 200)] = 0.0  # 2 to 5 ms before the first reflection
    for _ in range(rng.integers(3, 8)):
        rir[rng.integers(SAMPLE_RATE // 500, SAMPLE_RATE // 30)] += rng.uniform(-0.5, 0.5)
    rir[0] = max(1.0, 1.1 * np.abs(rir[1:]).max())  # the direct path dominates
    return rir / np.sqrt(np.sum(rir**2))


def colored_noise(n: int, rng: np.random.Generator) -> np.ndarray:
    """Noise with a power spectrum in 1/f^decay, decay -1 to 2 (blue to brown), unit RMS."""
    decay = rng.uniform(-1.0, 2.0)
    spec = np.fft.rfft(rng.standard_normal(n))
    f = np.maximum(np.fft.rfftfreq(n), 1.0 / n)
    out = np.fft.irfft(spec / f ** (decay / 2), n)
    return out / (out.std() + 1e-9)


def rms(x: np.ndarray) -> float:
    return float(np.sqrt(np.mean(x.astype(np.float64) ** 2))) + 1e-9


class Backgrounds:
    """Random pieces of the downloaded negative audio, to mix under a clip."""

    def __init__(self, files: list[Path]):
        self.files = files

    def piece(self, n: int, rng: np.random.Generator) -> np.ndarray | None:
        """`n` samples from a random file, looped if it is shorter; None without files or with silence."""
        if not self.files:
            return None
        path = self.files[rng.integers(len(self.files))]
        with wave.open(str(path), "rb") as w:
            frames = w.getnframes()
        if frames < n:
            x = read_wav(path)
            piece = np.tile(x, n // len(x) + 1)[:n]
        else:
            with wave.open(str(path), "rb") as w:  # only the n samples needed, not the 30 s file
                w.setpos(int(rng.integers(0, frames - n + 1)))
                piece = np.frombuffer(w.readframes(n), "<i2").astype(np.float32) / 32768
        return piece if rms(piece) > 1e-4 else None


def place(clip: np.ndarray, total: int, rng: np.random.Generator) -> np.ndarray:
    """The clip in a window of `total` samples, ending 0 to 200 ms before its end (its tail kept if too long)."""
    tail = int(rng.uniform(*TAIL_SECONDS) * SAMPLE_RATE)
    clip = clip[-(total - tail) :]
    out = np.zeros(total, np.float32)
    end = total - tail
    out[end - len(clip) : end] = clip
    return out


def augment(clip: np.ndarray, total: int, rng: np.random.Generator, backgrounds: Backgrounds) -> np.ndarray:
    """One augmented window of `total` samples, float32 in [-1, 1]."""
    x = clip.astype(np.float64)
    if rng.random() < P_DISTORTION:
        drive = rng.uniform(0.0001, 0.10)
        x = np.tanh(x * (1 + 50 * drive)) / np.tanh(1 + 50 * drive)
    if rng.random() < P_RIR:
        x = oaconvolve(x, synthetic_rir(rng))[: len(x)]  # by FFT: 15 to 250 times faster than np.convolve here
    speech = rms(x)
    window = place(x.astype(np.float32), total, rng).astype(np.float64)
    if rng.random() < P_COLORED:
        window += colored_noise(total, rng) * speech / 10 ** (rng.uniform(*COLORED_SNR_DB) / 20)
    if rng.random() < P_BACKGROUND:
        piece = backgrounds.piece(total, rng)
        if piece is not None:
            window += piece / rms(piece) * speech / 10 ** (rng.uniform(*BACKGROUND_SNR_DB) / 20)
    peak = np.abs(window).max() + 1e-9
    if peak > 1.0:
        window /= peak
    window *= 10 ** (rng.uniform(*GAIN_DB) / 20)
    return window.astype(np.float32)
