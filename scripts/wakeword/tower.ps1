# The synthetic wake word set on an NVIDIA GPU under Windows, in one command (JAR-124):
#   powershell -ExecutionPolicy Bypass -File scripts\wakeword\tower.ps1 [tower.py options]
# Installs uv 0.13.5 if missing, creates the environment under $env:JARVIS_TOWER_ROOT
# (default %USERPROFILE%\jarvis-wakeword), installs the checked CUDA wheels, then runs tower.py.
$ErrorActionPreference = "Stop"
$here = $PSScriptRoot
$root = if ($env:JARVIS_TOWER_ROOT) { $env:JARVIS_TOWER_ROOT } else { Join-Path $env:USERPROFILE "jarvis-wakeword" }
if (-not (Get-Command nvidia-smi -ErrorAction SilentlyContinue)) { throw "nvidia-smi not found: install the NVIDIA driver" }
if (-not (Get-Command uv -ErrorAction SilentlyContinue)) {
    powershell -ExecutionPolicy Bypass -c "irm https://astral.sh/uv/0.13.5/install.ps1 | iex"
    $env:Path = "$env:USERPROFILE\.local\bin;$env:Path"
}
New-Item -ItemType Directory -Force -Path $root | Out-Null
$python = Join-Path $root "venv\Scripts\python.exe"
function Check { if ($LASTEXITCODE -ne 0) { throw "step failed ($LASTEXITCODE)" } }
if (-not (Test-Path $python)) { uv venv --python 3.11 (Join-Path $root "venv"); Check }
$env:VIRTUAL_ENV = Join-Path $root "venv"
uv pip install -r (Join-Path $here "requirements-tower-windows.txt"); Check
uv pip install --index-url https://download.pytorch.org/whl/cu132 -r (Join-Path $here "requirements-tower-torch.txt"); Check
& $python (Join-Path $here "tower.py") --root $root @args; Check
