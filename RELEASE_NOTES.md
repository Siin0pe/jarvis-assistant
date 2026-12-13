# Release notes

The notes of each release, newest first: the updater shows them in the app, so they are written in French, for the people who use Jarvis. A section says what changes for them, without ticket or pull request numbers. Its heading is the version exactly, without the `v` of the tag (`## 0.2.0`, `## 0.2.0-beta.1`). A tag whose version has no section here, or an empty one, stops the release (`.github/scripts/release-notes.mjs`).

## 0.1.0-beta.4

- « Fonctions » dans les paramètres liste les plugins installés, leurs outils, et pour chaque outil : toujours, demander ou jamais.
- Jarvis se réveille quand il entend son nom dans ce que tu dis.
- Après une réponse, Jarvis écoute encore 20 secondes, puis attend son nom. Au bout de 5 minutes sans échange, la conversation se ferme et la suivante repart de zéro.
- « Pause » ou « arrête de m'écouter » met Jarvis en pause : il attend son nom ou le raccourci, et reprend la même conversation.
- Pendant que le modèle charge, Jarvis ne prend pas de demande.
- Plus de menu du navigateur au clic droit, et le texte de l'interface ne se sélectionne plus.
- La section « Confidentialité » ne garde que les réglages qui agissent.
- Les textes de l'accueil, des paramètres et des fenêtres sont plus courts.
- Les animations du cœur sont de retour.
