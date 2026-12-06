# Entraîner le mot-clé « Jarvis » sur la tour (GPU NVIDIA)

1. Prépare l'environnement avec l'amorce de JAR-124 (`tower.sh` sous Linux, `tower.ps1` sous Windows) : torch CUDA, sherpa-onnx, et les modèles `parakeet-tdt-0.6b-v3-int8`, `silero-vad-v6` et `jarvis-wakeword-features`.
2. Prends deux fichiers : le zip synthétique sorti par JAR-124, et le `out.zip` du kit d'enregistrement.
3. Lance une seule commande, depuis `scripts/wakeword/` :

```sh
python wakeword.py build --synthetic synthetique.zip --recordings out.zip --out essai1
```

4. Tu obtiens dans `essai1/` :
   - `jarvis.onnx` et `jarvis-verifier.onnx` ;
   - `SHA256SUMS` ;
   - `report.json`, qui donne le rappel, les mots proches acceptés et les faux réveils par heure, mesurés sur les prises gardées et l'heure d'ambiance.
5. Options : `--device cuda` impose le GPU (par défaut, le GPU s'il est vu, sinon le CPU), `--steps 50000`, `--threads 4`.
6. Le dossier `essai1/data/` garde ta voix : ne le mets jamais dans Git, ne l'envoie nulle part. Le vérificateur reste personnel et n'est pas publié.
