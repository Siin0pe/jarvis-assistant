# Générer le jeu synthétique « Jarvis » sur la tour NVIDIA (JAR-124)

1. Prérequis : le pilote NVIDIA 580 ou plus (CUDA 13 ; `nvidia-smi` répond), git, ~25 Go libres. Python n'est pas nécessaire : le script installe uv 0.13.5, qui fournit Python 3.11.
2. Depuis la racine du dépôt, une seule commande :
   - Linux : `bash scripts/wakeword/tower.sh`
   - Windows (PowerShell) : `powershell -ExecutionPolicy Bypass -File scripts\wakeword\tower.ps1`
3. Le script crée `~/jarvis-wakeword` (autre dossier : variable `JARVIS_TOWER_ROOT`), installe les roues CUDA (sherpa-onnx, onnxruntime-gpu et torch vérifiés par SHA-256), télécharge les voix et les bruits, vérifie que le GPU est bien utilisé, génère 12 000 « Jarvis » et 12 000 mots proches, calcule les caractéristiques, puis zippe le tout.
4. Interrompu ? Relancez la même commande : elle reprend où elle s'était arrêtée.
5. Résultat : `jarvis-wakeword-synthetic.zip` (l'entrée de `wakeword.py build`, voir `LISEZMOI.md`), `jarvis-wakeword-features.zip` (léger, sans l'audio) et `tower-report.json` (durées, volumes, GPU). Copiez `tower-report.json` dans JAR-124.
6. Options : `--positives N --negatives N`, `--jobs N` (processus de synthèse, 4 par défaut sur GPU), `--provider cuda` pour refuser le repli sur CPU.
