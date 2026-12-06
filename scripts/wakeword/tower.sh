#!/usr/bin/env bash
# The synthetic wake word set on an NVIDIA GPU under Linux, in one command (JAR-124):
#   bash scripts/wakeword/tower.sh [tower.py options, e.g. --positives 12000, or --install-only]
# Installs uv 0.13.5 if missing, creates the environment under $JARVIS_TOWER_ROOT
# (default ~/jarvis-wakeword), installs the checked CUDA wheels, then runs tower.py.
# --install-only stops once the models are installed, Silero VAD v6 included: what `wakeword.py build` needs.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="${JARVIS_TOWER_ROOT:-$HOME/jarvis-wakeword}"
command -v nvidia-smi >/dev/null || { echo "nvidia-smi not found: install the NVIDIA driver" >&2; exit 1; }
if ! command -v uv >/dev/null; then
  curl -LsSf https://astral.sh/uv/0.13.5/install.sh | sh
  export PATH="$HOME/.local/bin:$PATH"
fi
mkdir -p "$root"
[ -x "$root/venv/bin/python" ] || uv venv --python 3.11 "$root/venv"
export VIRTUAL_ENV="$root/venv"
uv pip install -r "$here/requirements-tower-linux.txt"
# torch last, from the CUDA index alone: its exact NVIDIA pins win, and onnxruntime-gpu accepts them.
uv pip install --index-url https://download.pytorch.org/whl/cu132 -r "$here/requirements-tower-torch.txt"
exec "$root/venv/bin/python" "$here/tower.py" --root "$root" "$@"
