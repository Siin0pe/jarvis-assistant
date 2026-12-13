# Release notes

The notes of each release, newest first: the updater shows them in the app, so they are written in French, for the people who use Jarvis. A section says what changes for them, without ticket or pull request numbers. Its heading is the version exactly, without the `v` of the tag (`## 0.2.0`, `## 0.2.0-beta.1`). A tag whose version has no section here, or an empty one, stops the release (`.github/scripts/release-notes.mjs`).

## 0.1.0-beta.5

- Tous les plugins sont installés : Mail, Agenda, Études, Office, Écriture et Écran rejoignent Fichiers, Rappels et Recherche web. Ils sont éteints au départ, sauf Rappels et Recherche web : tu les allumes dans « Fonctions ».
- Mail : Jarvis lit ta boîte, résume un fil, range tes mails selon tes règles et peut annuler un rangement. Il écrit à partir de tes modèles et t'envoie chaque mail pour accord avant de le faire partir.
- Agenda : ton planning, les créneaux libres et une annonce avant chaque événement, en local ou sur un calendrier CalDAV. Chaque invitation t'est montrée avant de partir.
- Les comptes des plugins se renseignent dans leurs réglages, et les mots de passe vont dans le coffre de Windows.
- Le modèle tient entièrement sur une carte graphique de 8 Go : les réponses arrivent plus vite et la voix suit le texte.
- « Jarvis » ou « stop » dit pendant que Jarvis parle le coupe tout de suite.
- Après « Jarvis » dit seul, Jarvis entend bien ta demande au lieu de rester à l'écoute sans répondre.
- Demande-lui quels plugins sont installés : il te les liste. Il te tutoie et ne lit plus de noms d'outils à voix haute.
- Le texte qui suit une action commence sur une nouvelle ligne, et une réponse longue s'ouvre en grand.
- Une mise à jour prête est signalée sur l'icône des paramètres et dans le menu de la zone de notification.
- La réponse ne s'affiche plus grisée ni décalée.
- Plus d'erreur au démarrage sur le dossier des rappels.
- En plein écran, chaque fonction qui a quelque chose à montrer a son bouton sur le côté. Il ouvre sa fenêtre, à commencer par celle des Rappels : la liste, ajouter, marquer fait, décaler.
- L'orb reste seule, sans texte à côté, et Alt+F4 ne la fait plus disparaître.
- L'installeur porte le logo de Jarvis.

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
