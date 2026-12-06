"""openWakeWord's two feature models, rebuilt from permissively licensed sources (JAR-90, ADR-0037).

openWakeWord v0.5.1's README puts « all of the included pre-trained models » under CC BY-NC-SA 4.0
and never says whether its `melspectrogram.onnx` and `embedding_model.onnx` are among them. Jarvis
builds its own copies, equal to v0.5.1's on the same input:

- `melspectrogram.onnx`: torch's Hann window (BSD-3-Clause) and torchaudio's Slaney mel filterbank
  (BSD-2-Clause), 512-point DFT as two convolutions (the legacy ONNX exporter has no complex STFT),
  power, 10·log10, floored at 80 dB below the peak of the whole batch as v0.5.1's graph does
  (torchaudio's `AmplitudeToDB` takes each clip's own peak), at openWakeWord's fixed parameters:
  400-sample window every 160 samples, no centering, 32 bands from 60 to 3,800 Hz.
- `embedding_model.onnx`: Google's `speech_embedding` v1 weights (Apache-2.0, Kaggle), in the layers of
  its own graph (`MudpuppyLite`), without the ReLU after the first convolution, as openWakeWord v0.5.1
  runs it: the wake word models are trained on those features.

Building needs Google's weights as a NumPy archive: `extract_google.py` reads them from the Kaggle
module with TensorFlow, in a throwaway virtual environment.
"""

from __future__ import annotations

from pathlib import Path

import numpy as np

from common import SAMPLE_RATE, DataError, sha256_file

N_FFT, WIN, HOP = 512, 400, 160
N_MELS, F_MIN, F_MAX = 32, 60.0, 3800.0
TOP_DB = 80.0

FEATURE_MODELS = {
    "melspectrogram.onnx": "319efbcc2bbb3420d4e228bb46a662f18ac80d93670b1f75ab4fc3e99ce4c000",
    "embedding_model.onnx": "f963f5342cd6b38f7652471a5b1714470c9b55aceb53b0a31bcfa89a5847ac6e",
}
"""SHA-256 of the two files `build` writes (torch 2.15.0+cpu, torchaudio 2.11.1+cpu, onnx 1.23.2):
the export is byte for byte reproducible, and `models.lock` (`jarvis-wakeword-features`) pins them."""

PREFIX = "embeddings/state/MudpuppyLite/"
BN_EPSILON = 0.0010000000474974513
LEAK, FLOOR = 0.20000000298023224, -0.4000000059604645
"""Constants of Google's graph: batch norm epsilon, leaky slope, then a floor at -0.4."""

BLOCKS: list[tuple] = [
    ("conv", 1, (1, 3)),
    ("conv", 2, (3, 1)),
    ("pool", (2, 2)),
    ("conv", 3, (1, 3)),
    ("conv", 4, (3, 1)),
    ("conv", 5, (1, 3)),
    ("conv", 6, (3, 1)),
    ("pool", (1, 2)),
    ("conv", 7, (1, 3)),
    ("conv", 8, (3, 1)),
    ("conv", 9, (1, 3)),
    ("conv", 10, (3, 1)),
    ("pool", (2, 2)),
    ("conv", 11, (1, 3)),
    ("conv", 12, (3, 1)),
    ("conv", 13, (1, 3)),
    ("conv", 14, (3, 1)),
    ("pool", (1, 2)),
    ("conv", 15, (1, 3)),
    ("conv", 16, (3, 1)),
    ("conv", 17, (1, 3)),
    ("conv", 18, (3, 1)),
    ("pool", (2, 2)),
]
"""After the first 3×3 convolution: convolution n uses Google's `Conv_{n-1}` weights (`Conv` for 1)
and, but for the last one, `BatchNorm_n`. A (1, 3) kernel spans frequency, padded to keep its size
(TF's SAME); a (3, 1) kernel spans time, unpadded (VALID). The last convolution (19) follows the
last pooling, with no batch norm."""


def mel_module():
    """openWakeWord's log-mel features: (batch, samples) of int16-scaled floats → (batch, 1, frames, 32)."""
    import torch
    import torchaudio

    class Mel(torch.nn.Module):
        def __init__(self):
            super().__init__()
            window = torch.zeros(N_FFT)
            left = (N_FFT - WIN) // 2
            window[left : left + WIN] = torch.hann_window(WIN)  # centred in n_fft, as torch.stft pads it
            k = torch.arange(N_FFT // 2 + 1, dtype=torch.float64)[:, None]
            n = torch.arange(N_FFT, dtype=torch.float64)[None, :]
            angle = 2 * torch.pi * k * n / N_FFT
            self.register_buffer("real", (torch.cos(angle) * window).float()[:, None, :])
            self.register_buffer("imag", (-torch.sin(angle) * window).float()[:, None, :])
            self.register_buffer(
                "fbank",
                torchaudio.functional.melscale_fbanks(
                    N_FFT // 2 + 1, F_MIN, F_MAX, N_MELS, SAMPLE_RATE, norm="slaney", mel_scale="slaney"
                ),
            )

        def forward(self, x):
            x = x[:, None, :]
            re = torch.nn.functional.conv1d(x, self.real, stride=HOP)
            im = torch.nn.functional.conv1d(x, self.imag, stride=HOP)
            power = (re**2 + im**2).transpose(1, 2)
            db = 10 * torch.log10(torch.clamp(power @ self.fbank, min=1e-10))
            return torch.maximum(db, db.max() - TOP_DB)[:, None]  # the batch's peak, as v0.5.1

    return Mel().eval()


def embedding_module(weights: dict[str, np.ndarray], google_relu: bool = False):
    """Google's speech embedding after its log-mel features: (batch, 76, 32, 1) → (batch, 1, 1, 96).

    `google_relu` keeps the ReLU of Google's graph after the first convolution, which openWakeWord
    v0.5.1 drops; it serves only to check the weights against Google's own graph.
    """
    import torch
    import torch.nn.functional as F

    def tensor(name: str) -> torch.Tensor:
        if PREFIX + name not in weights:
            raise DataError(f"Google's weights lack {name}")
        return torch.tensor(np.asarray(weights[PREFIX + name], np.float32))

    class Embedding(torch.nn.Module):
        def __init__(self):
            super().__init__()
            first = tensor("ZeroMeanConv2d/weights")
            first = first - first.mean(dim=(0, 1), keepdim=True)  # ZeroMeanConv2d centres its kernel
            kernels = [first] + [tensor("Conv/weights" if n == 1 else f"Conv_{n - 1}/weights") for n in range(1, 20)]
            for n, k in enumerate(kernels):
                self.register_buffer(f"k{n}", k.permute(3, 2, 0, 1).contiguous())  # HWIO → OIHW
            for n in range(19):
                bn = "BatchNorm" if n == 0 else f"BatchNorm_{n}"
                gamma, beta = tensor(f"{bn}/gamma"), tensor(f"{bn}/beta")
                mean, var = tensor(f"{bn}/moving_mean"), tensor(f"{bn}/moving_variance")
                scale = gamma / torch.sqrt(var + BN_EPSILON)
                self.register_buffer(f"s{n}", scale[None, :, None, None])
                self.register_buffer(f"b{n}", (beta - mean * scale)[None, :, None, None])

        def norm(self, x, n: int):
            x = x * getattr(self, f"s{n}") + getattr(self, f"b{n}")
            return torch.clamp(torch.maximum(x * LEAK, x), min=FLOOR)

        def forward(self, x):
            x = F.pad(x.permute(0, 3, 1, 2), (1, 1, 0, 0))  # NHWC → NCHW, frequency padded by one
            x = F.conv2d(x, self.k0)
            if google_relu:
                x = torch.relu(x)
            x = self.norm(x, 0)
            for block in BLOCKS:
                if block[0] == "pool":
                    x = F.max_pool2d(x, block[1], block[1])
                    continue
                _, n, (_, freq) = block
                if freq == 3:
                    x = F.pad(x, (1, 1, 0, 0))
                x = self.norm(F.conv2d(x, getattr(self, f"k{n}")), n)
            return F.conv2d(x, self.k19).permute(0, 2, 3, 1)  # NCHW → NHWC

    return Embedding().eval()


def export(out: Path, weights: dict[str, np.ndarray]) -> dict[str, str]:
    """Writes both models under `out` with openWakeWord v0.5.1's input and output names; returns their SHA-256."""
    import torch

    out.mkdir(parents=True, exist_ok=True)
    torch.onnx.export(
        mel_module(),
        (torch.randn(1, 2 * SAMPLE_RATE) * 3000,),
        str(out / "melspectrogram.onnx"),
        opset_version=13,
        dynamo=False,
        input_names=["input"],
        output_names=["output"],
        dynamic_axes={"input": {0: "batch_size", 1: "samples"}, "output": {0: "time", 2: "frames"}},
    )
    torch.onnx.export(
        embedding_module(weights),
        (torch.zeros(1, 76, N_MELS, 1),),
        str(out / "embedding_model.onnx"),
        opset_version=13,
        dynamo=False,
        input_names=["input_1"],
        output_names=["conv2d_19"],
        dynamic_axes={"input_1": {0: "batch"}, "conv2d_19": {0: "batch"}},
    )
    return {name: sha256_file(out / name) for name in FEATURE_MODELS}
