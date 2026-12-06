"""Reads Google's `speech_embedding` weights out of its Kaggle archive into a NumPy file (JAR-90).

Needs TensorFlow, which the other scripts do not: run it from a throwaway virtual environment, then
delete it (about 1.5 GB), for example:

    uv venv /tmp/tf-venv --python 3.11
    uv pip install --no-cache --python /tmp/tf-venv/bin/python tensorflow-cpu==2.22.0
    /tmp/tf-venv/bin/python scripts/wakeword/extract_google.py <archive.tar.gz> <weights.npz>
    rm -rf /tmp/tf-venv

The archive is `https://www.kaggle.com/api/v1/models/google/speech-embedding/tensorFlow1/speech-embedding/1/download`
(Apache-2.0), checked by SHA-256 before it is read. Only this file's standard library and TensorFlow are
used, so it runs without the other scripts' requirements.
"""

import hashlib
import sys
import tarfile
import tempfile
from pathlib import Path

ARCHIVE_SHA256 = "0f626c42009c1eb916401b7b2800229a211e43100115bc591b9afbf1b60da27f"


def main(archive: Path, out: Path) -> int:
    with archive.open("rb") as f:
        digest = hashlib.file_digest(f, "sha256").hexdigest()
    if digest != ARCHIVE_SHA256:
        print(f"error: {archive} has SHA-256 {digest}, expected {ARCHIVE_SHA256}", file=sys.stderr)
        return 1
    import numpy as np
    import tensorflow as tf

    with tempfile.TemporaryDirectory() as tmp:
        with tarfile.open(archive, "r:gz") as tar:
            tar.extractall(tmp, filter="data")
        reader = tf.train.load_checkpoint(str(Path(tmp) / "variables" / "variables"))
        names = sorted(reader.get_variable_to_shape_map())
        np.savez(out, **{name: reader.get_tensor(name) for name in names})
    print(f"{len(names)} tensors written to {out}")
    return 0


if __name__ == "__main__":
    if len(sys.argv) != 3:
        print("usage: extract_google.py <archive.tar.gz> <weights.npz>", file=sys.stderr)
        sys.exit(2)
    sys.exit(main(Path(sys.argv[1]), Path(sys.argv[2])))
