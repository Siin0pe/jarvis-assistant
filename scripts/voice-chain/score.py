"""The wake word model's best score on each clip, offline (JAR-139).

    python score.py <scripts/wakeword folder> <jarvis.onnx> <clip folder>

Reads each 16 kHz WAV of the folder with a second of silence on each side,
through openWakeWord's feature models (`scripts/wakeword/features.py`) and
the classifier, and prints the highest score of its windows. The recette
compares it with what the chain heard: a clip under the threshold (0.5) is
a miss of the model, not of the chain.
"""

import glob
import sys
from pathlib import Path

import numpy as np
import onnxruntime
import soundfile

RATE = 16_000
WINDOWS = 16


def main(wakeword, model, clips):
    sys.path.insert(0, str(wakeword))
    from features import OwwFeatures

    features = OwwFeatures(2)
    classifier = onnxruntime.InferenceSession(str(model))
    name = classifier.get_inputs()[0].name
    silence = np.zeros(RATE, np.float32)
    for path in sorted(glob.glob(str(clips / "*.wav"))):
        samples, rate = soundfile.read(path, dtype="float32")
        if rate != RATE:
            raise SystemExit(f"{path}: {rate} Hz, expected {RATE}")
        embeddings = features.streaming_embeddings(np.concatenate([silence, samples, silence]))
        if len(embeddings) < WINDOWS:
            continue
        windows = np.stack([embeddings[i : i + WINDOWS] for i in range(len(embeddings) - WINDOWS + 1)])
        scores = classifier.run(None, {name: windows.astype(np.float32)})[0].ravel()
        print(Path(path).name, round(float(scores.max()), 3))


if __name__ == "__main__":
    main(Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3]))
