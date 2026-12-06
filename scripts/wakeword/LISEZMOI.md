# Entraîner le mot-clé « Jarvis » sur la tour (GPU NVIDIA)

1. Installe l'environnement et les modèles, sans régénérer le jeu synthétique : `tower.ps1 --install-only` sous Windows, `tower.sh --install-only` sous Linux. Le script crée `~/jarvis-wakeword/venv` avec torch 2.15.0 CUDA, puis installe dans `~/jarvis-wakeword/models` les modèles dont `build` a besoin : Silero VAD v6, Parakeet et les modèles de caractéristiques. Pour changer ce dossier, utilise `JARVIS_TOWER_ROOT`.
2. Il te faut deux sortes de zips :
   - `jarvis-wakeword-synthetic.zip`, sorti par JAR-124 ;
   - les `jarvis-enregistrements-<prénom>-<date>.zip` de la page `jarvis-kit.html`, un par personne (le `out.zip` de `record.py` marche aussi).
3. Lance une seule commande, depuis `scripts/wakeword/`. Sous Windows, le Python est `venv\Scripts\python.exe`.

```sh
JARVIS_BENCH_MODELS=~/jarvis-wakeword/models ~/jarvis-wakeword/venv/bin/python wakeword.py build \
  --synthetic ~/jarvis-wakeword/jarvis-wakeword-synthetic.zip --recordings jarvis-enregistrements-*.zip \
  --negatives ~/jarvis-wakeword/negatives --synthetic-rounds 2 --jobs 5 --out essai2
```

4. `--negatives` télécharge environ 126 h de vrais négatifs, une seule fois : de la parole française et anglaise, de la musique et du bruit, tous sous une licence qui permet un usage commercial. Le détail est dans `negatives.py`. Le script en calcule les caractéristiques, puis supprime l'audio. Le dossier sert ensuite à chaque `build`. Si la commande est interrompue, relance-la : elle reprend où elle s'était arrêtée, y compris au milieu d'un téléchargement.
5. Tu obtiens dans `essai2/` : `jarvis.onnx`, `jarvis-verifier.onnx`, `SHA256SUMS` et `report.json`. Dans `report.json`, regarde :
   - `main.thresholds` : le rappel et les faux réveils par heure pour chaque seuil, mesurés sur environ 10 h de vraie parole que l'entraînement n'a jamais vue. `for_target` donne le plus petit seuil qui reste sous 1 et sous 0,2 faux réveil par heure.
   - `evaluation.thresholds` : la même chose sur tes prises gardées et ton ambiance, avec et sans le vérificateur.
6. Options : `--device cuda` impose le GPU (par défaut : le GPU s'il est vu, sinon le CPU), `--steps 50000`, `--threads 4`, `--jobs N` (processus de calcul des caractéristiques).
7. Pour la série, les prises sont gardées sur l'avis de la détection de parole : un seul segment de parole juste après le top, de 0,3 à 1,2 s, ni saturé ni trop faible. Parakeet ne sert plus que d'indice : il entend « Ciao » ou « Charlie » pour un « Jarvis » dit seul.
8. Le dossier `essai2/data/` garde ta voix : ne le mets jamais dans Git et ne l'envoie nulle part. Le vérificateur reste personnel et n'est pas publié.
