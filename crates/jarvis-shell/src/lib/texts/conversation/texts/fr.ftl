# The HUD's texts (ADR-0175): the approval card, the answer, the entry, the popups and the privacy page.
conversation-approval-waiting = J'attends ta réponse
conversation-approval-run = Lancer
conversation-approval-no = Non
conversation-approval-addConnection = Ajouter
conversation-approval-addConnectionAnyway = Ajouter quand même
conversation-approval-link-gmail = Lier ma boîte
conversation-approval-link-google_calendar = Lier mon agenda
conversation-approval-link-google_drive = Lier mon Drive
conversation-approval-link-google_sheets = Lier mes tableaux
conversation-approval-link-google_docs = Lier mes documents
conversation-approval-link-google_slides = Lier mes présentations
conversation-approval-link-outlook = Lier ma boîte
conversation-approval-notNow = Pas maintenant
conversation-approval-alwaysTool = Toujours pour cet outil
conversation-approval-folder = Dans
conversation-approval-voiceBoth = Tu peux aussi dire « oui » ou « non ».
conversation-approval-voiceNo = Tu peux aussi dire « non » ; « oui » se donne ici.
conversation-approval-keysRun = Entrée pour lancer, Échap pour refuser
conversation-approval-keysNo = Échap pour refuser
conversation-approval-refused = La réponse n'a pas été prise. Réessaie dans un instant.
conversation-approval-unsent = Jarvis n'a pas reçu ta réponse.
conversation-answer-region = Réponse de Jarvis
conversation-answer-open = Entrée pour l'ouvrir en grand
conversation-answer-request = Ta demande
conversation-answer-receipts = Actions de Jarvis
conversation-answer-interrupted = Réponse arrêtée.
conversation-answer-failed = La réponse a échoué.
conversation-answer-answering = Jarvis répond
conversation-answer-answered = Jarvis a répondu
conversation-answer-show = Voir la réponse
conversation-exchanges-title = Derniers échanges
conversation-exchanges-allHistory = Tout l'historique
conversation-microphone-cut = Couper le micro
conversation-microphone-open = Rétablir le micro
conversation-microphone-talk = Parler
conversation-microphone-hold = Maintenir pour parler
conversation-microphone-holdHint = Pour parler, maintiens Espace, Entrée ou le bouton de la souris enfoncé.
conversation-microphone-muted = Micro coupé
conversation-microphone-noDevice = Aucun micro
conversation-microphone-unavailable = Voix indisponible
conversation-microphone-starting = La voix démarre
conversation-microphone-refused = Le micro n'a pas changé. Réessaie dans un instant.
conversation-microphone-unreachable = Jarvis ne répond pas : le micro n'a pas changé.
conversation-microphone-wakeRefused = L'écoute n'a pas démarré. Réessaie dans un instant.
conversation-microphone-wakeUnreachable = Jarvis ne répond pas : l'écoute n'a pas démarré.
conversation-files-attached = Fichiers joints
conversation-files-remove = Retirer { $name }
conversation-entry-open = Écrire
conversation-entry-attach = Joindre des fichiers
conversation-entry-paste = Coller
conversation-entry-pasteFailed = Jarvis n'a pas pu coller. Essaie Ctrl + V.
conversation-entry-pasteNothing = Rien à coller : copie un texte ou une image.
conversation-entry-pasteFile = Seuls un texte ou une image PNG ou JPEG se collent. Joins ce fichier avec +.
conversation-entry-saveFailed = Jarvis n'a pas pu enregistrer l'image. Colle-la encore et choisis un autre dossier.
conversation-entry-pickFailed = Jarvis n'a pas pu ouvrir le choix des fichiers.
conversation-entry-label = Écrire à Jarvis
conversation-entry-placeholder = Écris ta demande, Entrée pour l'envoyer
conversation-entry-send = Envoyer
conversation-entry-stop = Arrêter
conversation-entry-unreachable = Jarvis ne répond pas : la demande n'est pas partie.
conversation-entry-modelUnavailable = Le modèle n'est pas prêt : réessaie dans un instant.
conversation-entry-updateInstalling = Jarvis se met à jour : réessaie dans un instant.
conversation-entry-refused = Jarvis n'a pas pu prendre la demande.
conversation-suggestions-label = Suggestions de demandes
conversation-voiceOutput-cut = Couper le son
conversation-voiceOutput-restore = Rétablir le son
conversation-voiceOutput-refused = La voix n'a pas changé. Réessaie dans un instant.
conversation-voiceOutput-unreachable = Jarvis ne répond pas : la voix n'a pas changé.
conversation-popups-close = Fermer
conversation-popups-refused = Jarvis n'a pas pu le faire. Réessaie dans un instant.
conversation-popups-web-sources = Sources
conversation-popups-web-noLink = adresse non ouvrable
conversation-popups-screen-title = Regard sur l'écran
conversation-popups-screen-modes-zone = Zone
conversation-popups-screen-modes-window = Fenêtre
conversation-popups-screen-modes-screen = Écran entier
conversation-popups-screen-lookingArea = Jarvis regarde la zone choisie.
conversation-popups-file-since-seconds = il y a quelques secondes
conversation-popups-file-since-minute = il y a une minute
conversation-popups-file-since-hour = il y a une heure
conversation-popups-file-diff = Lignes modifiées
conversation-popups-file-kinds-kept = inchangée
conversation-popups-file-kinds-removed = retirée
conversation-popups-file-kinds-added = ajoutée
conversation-popups-file-undo = Annuler la modification
conversation-popups-file-undone = Modification annulée.
conversation-popups-file-open = Ouvrir le fichier
conversation-popups-office-tracked = En suivi des modifications.
conversation-popups-office-list = Modifications
conversation-popups-office-acceptAll = Accepter tout
conversation-popups-office-open = Ouvrir dans Office
conversation-popups-office-cancel = Annuler
privacy-eraseTitle = Effacer
privacy-memories = Souvenirs
privacy-conversations = Historique
privacy-foldersTitle = Dossiers
privacy-dataFolder = Données
privacy-logs = Journaux
privacy-open = Ouvrir
privacy-openFailed = Jarvis n'a pas pu ouvrir le dossier.
conversation-approval-untrusted = Cette étape suit { $sources } : vérifie que c'est bien ta demande.
conversation-approval-earlierId = Cet élément vient d'une demande précédente : vérifie que c'est bien le bon.
conversation-answer-receiptsAlone = { $count ->
    [one] { $count } action
   *[other] { $count } actions
}
conversation-answer-receiptsMore = { $count ->
    [one] et { $count } autre action
   *[other] et { $count } autres actions
}
conversation-answer-receiptsNotDone = { $actions }, dont { $count ->
    [one] { $count } en échec ou refusée
   *[other] { $count } en échec ou refusées
}
conversation-popups-web-query = Recherche : { $query }
conversation-popups-web-cite = Source { $number } : { $title }
conversation-popups-web-unknownCite = Source { $number } introuvable
conversation-popups-file-title = Jarvis a modifié { $file }
conversation-popups-file-subtitle = Dans { $folder }, { $since }
conversation-popups-file-since-minutes = { $count ->
    [one] il y a { $count } minute
   *[other] il y a { $count } minutes
}
conversation-popups-file-since-hours = { $count ->
    [one] il y a { $count } heure
   *[other] il y a { $count } heures
}
conversation-popups-file-line = ligne { $line }
conversation-popups-office-changes = { $count ->
    [one] { $count } modification dans { $document }
   *[other] { $count } modifications dans { $document }
}
conversation-popups-office-showIn = Voir dans { $app }
conversation-popups-office-slideAdded = Diapositive { $slide } ajoutée à { $document }
conversation-suggestions-accounts-list_events = Qu'est-ce que j'ai de prévu ?
conversation-suggestions-accounts-search_threads = Cherche dans mes e-mails
