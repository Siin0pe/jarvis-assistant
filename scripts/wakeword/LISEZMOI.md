# Entraîner le mot-clé « Jarvis » sur la tour (GPU NVIDIA)

1. Lance d'abord l'amorce de JAR-124 (`tower.sh` sous Linux, `tower.ps1` sous Windows). Elle crée `~/jarvis-wakeword/venv`, avec torch 2.15.0 CUDA, puis installe les modèles dans `~/jarvis-wakeword/models`. Pour changer ce dossier, utilise `JARVIS_TOWER_ROOT`.
2. Il te faut deux sortes de zips : `jarvis-wakeword-synthetic.zip`, sorti par JAR-124, et les `jarvis-enregistrements-<prénom>-<date>.zip` de la page `jarvis-kit.html`, un par personne (le `out.zip` de `record.py` marche aussi).
3. Lance une seule commande, depuis `scripts/wakeword/`. Sous Windows, le Python est `venv\Scripts\python.exe`.

```sh
JARVIS_BENCH_MODELS=~/jarvis-wakeword/models ~/jarvis-wakeword/venv/bin/python wakeword.py build \
  --synthetic ~/jarvis-wakeword/jarvis-wakeword-synthetic.zip --recordings jarvis-enregistrements-*.zip --out essai1
```

4. Tu obtiens dans `essai1/` : `jarvis.onnx`, `jarvis-verifier.onnx`, `SHA256SUMS`, et `report.json`, qui donne le rappel, les mots proches acceptés et les faux réveils par heure, mesurés sur les prises gardées et l'heure d'ambiance.
5. Options : `--device cuda` impose le GPU (par défaut, le GPU s'il est vu, sinon le CPU), `--steps 50000`, `--threads 4`. La détection de parole, Parakeet et les caractéristiques restent sur le CPU, pour éviter le conflit de DLL de sherpa-onnx sous Windows.
6. Le dossier `essai1/data/` garde ta voix : ne le mets jamais dans Git, ne l'envoie nulle part. Le vérificateur reste personnel et n'est pas publié.
