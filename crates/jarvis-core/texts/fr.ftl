# Catalogue du cœur (ADR-0175) : ce que Jarvis affiche et dit.
paused = Je me mets en pause.
here = Oui, je suis là.
goodbye = Au revoir.
nothing-said = Je n'ai encore rien répondu.
still-answering = Je n'ai pas fini de répondre.
confirm-on-screen = Confirme celle-là à l'écran.
no-card-open = Je ne t'avais rien demandé.
unclear-answer = Je n'ai pas compris si je dois le faire.
new-conversation = Nouvelle conversation.
voice-off = Ma voix est coupée : je réponds par écrit.
voice-on = Ma voix est rallumée.
relaunching = Je le relance.
model-not-ready = Le modèle n'est pas encore prêt.
too-many-files = Je prends 10 fichiers au plus par demande.
too-many-images = Je regarde 4 images au plus par demande.
images-unseen = Je ne peux pas voir { $names } : le modèle choisi ne lit pas les images.
images-not-opened = Je n'ai pas pu ouvrir { $names } : vérifie dans Fonctions que la lecture des fichiers est activée.
long-file-reading = C'est un long fichier, je le lis en entier.
long-file-partly-read = { $name } est trop long pour que je le lise en entier : je n'en lis que le début.
update-installing = Jarvis se met à jour : redemande dans un instant.
voice-cannot-speak = Cette voix ne peut pas parler pour l'instant.
voices-unreadable = Les voix installées ne peuvent pas être lues.
theme-not-recorded = Le thème est appliqué, mais il sera perdu au prochain démarrage.
model-down = Le modèle est arrêté. Relance-le dans les réglages.
working-on-it = Je m'en occupe.
part-not-read = Une partie n'est pas lue : réponds à l'écran.
voice-on-not-recorded = Ma voix est rallumée, mais elle sera coupée au prochain démarrage.
voice-off-not-recorded = Ma voix est coupée, mais elle reviendra au prochain démarrage.
push-to-talk-on = « Appuyer pour parler » est activé : maintiens Espace dans ma fenêtre pour me parler.
microphone-off = Mon micro est coupé : rétablis-le sur l'écran principal.
voice-settings-refused = Les réglages sont appliqués, sauf ceux de la voix.
settings-not-recorded = Les réglages sont appliqués, mais je n'ai pas pu les enregistrer : ils seront perdus au prochain démarrage.
model-switch-refused = Je n'ai pas pu changer de modèle.
permissions-not-saved = Je n'ai pas pu enregistrer les autorisations : elles valent jusqu'à la fermeture de Jarvis.
memory-refusal-empty = Écris le texte du souvenir.
memory-refusal-preference-too-long = Une préférence tient en { $max } caractères au plus : raccourcis-la.
memory-refusal-procedure-too-long = Une procédure tient en { $max } caractères au plus : raccourcis-la.
memory-refusal-too-long = Ce texte est trop long : raccourcis-le.
preference-noted = C'est noté : { $text }. Pour l'oublier, ouvre « Écoute et mémoire ».
procedure-noted = Procédure notée pour « { $task } ». Pour la modifier ou l'oublier, ouvre « Écoute et mémoire ».
tool-quoted = « { $label } »
setting-changed-notice = J'ai passé le réglage { $name } { $from } à { $after }. Pour revenir en arrière, demande-moi de remettre « { $before } », ou passe par les Réglages.
setting-from =
    { $vowel ->
        [yes] d'{ $value }
       *[no] de { $value }
    }
answer-cut-too-long = Je m'arrête là, c'était trop long. Demande-moi la suite si tu veux.
request-too-long = C'est trop long pour moi. Raccourcis ta demande.
not-done-yet = Je ne l'ai pas encore fait.
declined = D'accord, je ne le fais pas.
mail-correction-draft = Je corrige : c'est un brouillon, il n'est pas envoyé.
mail-correction-not-sent = Je corrige : aucun mail n'a été envoyé.
mail-correction-not-written = Je corrige : aucun mail n'a été créé.
mail-link-hint = Lie d'abord ta boîte mail dans « Fonctions ».
answer-not-counted = Ce n'est pas pris en compte.
question-still = La question reste : { $question }
profile-stayed = Le modèle « { $next } » n'a pas pu démarrer, je reste sur le modèle « { $previous } ».
profile-neither = Le modèle « { $next } » n'a pas pu démarrer, et le modèle « { $previous } » non plus.
profile-not-recorded = Je suis passé au modèle « { $next } », mais je reprendrai l'ancien au prochain démarrage.
profile-switch-failed = Le changement de modèle a échoué.
profile-restart-failed = Le modèle « { $profile } » n'a pas pu redémarrer.
profile-smaller-context = Le modèle « { $profile } » n'a pas démarré avec un contexte de { $asked }k, je repars à 32k.
profile-start-failed = Le modèle « { $profile } » n'a pas pu démarrer.
plugin-given-up = La fonction { $name } ne répond plus, je l'ai coupée. Tu veux que je la relance ?
plugin-given-up-again = La fonction { $name } a replanté aussitôt relancée : je la laisse coupée.
plugin-not-recorded = La fonction { $name } reprendra son ancien réglage au prochain démarrage.
plugins-also-disabled = J'ai aussi désactivé { $names }.
list-and = { $rest } et { $last }
tool-ui-show = Afficher une vue
tool-listen-pause = Se mettre en pause
tool-turn-stop = Arrêter de parler
tool-load-skill = Lire une compétence
tool-settings-get = Lire les réglages
tool-settings-set = Changer un réglage
tool-memory-remember = Retenir une préférence ou une procédure
tool-plugins-list = Lister les fonctions
tool-plugins-enable = Activer une fonction
tool-connections-find = Chercher un serveur
tool-connections-add = Ajouter une connexion
tool-connections-link = Lier un compte
tool-tools-load = Charger des outils
remembered-receipt = Retenu : « { $text } »
remember-step = Retenir « { $text } »
procedure-remembered-receipt = Procédure retenue pour « { $task } »
remember-procedure-step = Retenir la procédure pour « { $task } »
plugin-turned-on = Fonction activée
turn-on-plugin = Activer la fonction { $plugin }
turn-on-named-plugin = Activer la fonction { $name }
account-linked = Compte lié : { $name }
account-link = Lier { $name }
account-google-calendar = Google Agenda
account-outlook-calendar = Agenda Outlook
account-awaited = J'attends que tu te connectes à { $name } dans ton navigateur. Pour ne plus attendre, dis « Jarvis, stop ».
connection-card = Ajouter la connexion { $host }. Elle pourra lire et modifier ce à quoi ton compte lui donne accès.
connection-added = Connexion ajoutée : { $host }
connection-add = Ajouter la connexion { $host }
link-gmail-title = Lier ta boîte Gmail
link-gmail-gives = Je pourrai lire et ranger tes mails, écrire des brouillons, et envoyer un mail avec ton accord à chaque fois. Si Google le demande, sa page s'ouvre dans ton navigateur, puis je reprends ta demande.
link-outlook-title = Lier ta boîte Outlook
link-outlook-gives = Je pourrai lire tes mails, écrire des brouillons, et envoyer un mail avec ton accord à chaque fois. La page de Microsoft s'ouvre dans ton navigateur, puis je reprends ta demande.
link-outlook-calendar-title = Lier ton agenda Outlook
link-outlook-calendar-gives = Je pourrai lire tes événements, en créer et les modifier. La page de Microsoft s'ouvre dans ton navigateur, puis je reprends ta demande.
link-calendar-title = Lier ton agenda Google
link-calendar-gives = Je pourrai lire tes événements, en créer, les modifier et répondre aux invitations. Si Google le demande, sa page s'ouvre dans ton navigateur, puis je reprends ta demande.
link-drive-title = Lier ton Google Drive
link-drive-gives = Je pourrai chercher et lire tes fichiers, en créer, et modifier ceux que j'ai créés. Partager un fichier ou le mettre à la corbeille demandera ton accord à chaque fois. Si Google le demande, sa page s'ouvre dans ton navigateur, puis je reprends ta demande.
link-sheets-title = Lier ton Google Sheets
link-sheets-gives = Je pourrai lire tes tableaux et y écrire. Écrire une formule ou vider des cases demandera ton accord à chaque fois. Si Google le demande, sa page s'ouvre dans ton navigateur, puis je reprends ta demande.
link-docs-title = Lier ton Google Docs
link-docs-gives = Je pourrai lire tes documents et y ajouter du texte. Remplacer du texte demandera ton accord à chaque fois. Si Google le demande, sa page s'ouvre dans ton navigateur, puis je reprends ta demande.
link-slides-title = Lier ton Google Slides
link-slides-gives = Je pourrai lire tes présentations et y ajouter des diapos. Remplacer du texte demandera ton accord à chaque fois. Si Google le demande, sa page s'ouvre dans ton navigateur, puis je reprends ta demande.
name-after = {" "}: « { $name } »
plan-start = Je vais { $steps }
plan-ask = , je le fais ?
use-a-tool = Utiliser un outil
said-holds-one = { $said }, qui contient le dossier protégé { $folder }
said-holds-several = { $said }, qui contient les dossiers protégés { $folders }
summary-holds-one = { $summary } (contient le dossier protégé { $folder })
summary-holds-several = { $summary } (contient les dossiers protégés { $folders })
with-content = { $step } et tout ce qu'il contient
lost-without-bin = , définitivement si la corbeille est désactivée ou trop petite
delete-folder = Supprimer un dossier et tout ce qu'il contient
folder-deletion-switch = Supprimer les dossiers remplis
receipt-sent = { $done } à { $to }
receipt-done = Fait : { $step }
action-online = Une action en ligne
action-unknown = Une action
local-action-done = Fait : Une action
online-action-done = Fait : Une action en ligne
use-tool-online = Utiliser « { $tool } » en ligne
mail-send = Envoyer un mail à { $to }
mail-forward = Transférer un mail à { $to }
field-line = { $label } : { $value }
field-to = À
field-cc = Copie
field-bcc = Copie cachée
field-subject = Objet
field-reply = En réponse au mail
replacement =
    Remplacer : { $find }
    Par : { $replace }
replacement-empty =
    Remplacer : { $find }
    Par : (vide)
doc-append = Ajouter du texte à la fin de « { $name } » (premier onglet)
doc-replace = Remplacer toutes les occurrences dans « { $name } »
slide-replace = Remplacer toutes les occurrences dans « { $name } », en respectant la casse
slide-add = Ajouter une diapo à la fin de « { $name } »
slide-added-text =
    Titre : { $title }
    Texte : { $text }
role-view = lire
role-comment = commenter
role-edit = modifier
file-create = Créer un fichier
file-create-named = Créer le fichier « { $title } »
file-type = Type : { $mime }
file-copy-as = Copier « { $file } » en « { $title } »
file-copy = Copier « { $file } »
file-rename = Renommer « { $file } » en « { $title } »
file-update = Modifier « { $file } »
file-new-name = Nouveau nom : { $title }
file-description-cleared = Description : (effacée)
file-description = Description : { $description }
file-starred = Favori : oui
file-unstarred = Favori : non
file-share = Partager « { $file } » avec { $email } ({ $role })
file-share-detail =
    Fichier : { $file }
    Avec : { $email }
    Droit : { $role }
file-trash = Mettre « { $file } » à la corbeille
cells-clear =
    { $count ->
        [1] Vider des cellules de « { $name } » (plage { $ranges })
       *[other] Vider des cellules de « { $name } » (plages { $ranges })
    }
rows-append =
    { $count ->
        [1] Ajouter une ligne à « { $name } » (plage { $range })
       *[other] Ajouter { $count } lignes à « { $name } » (plage { $range })
    }
cells-write = Écrire des cellules de « { $name } » (plage { $range })
formulas-write =
    { $count ->
        [1] Écrire une formule dans « { $name } » (plage { $range })
       *[other] Écrire des formules dans « { $name } » (plage { $range })
    }
cell-unchanged = (inchangée)
cell-empty = (vide)
step-set-setting = passer le réglage { $name } à { $value }
value-on = activé
value-off = désactivé
value-none = aucune
value-default = par défaut
value-dark = sombre
value-light-theme = clair
value-language = { $code ->
    [fr] français
    [en] anglais
   *[other] { $code }
}
value-beta = bêta
value-stable = stable
value-left = gauche
value-top = haut
value-right = droite
value-full-screen = plein écran
value-borderless = plein écran fenêtré
value-windowed = fenêtré
value-medium = moyen
value-heavy = lourd
value-fast = rapide
value-precise = précise
value-automatic = automatique
value-processor = processeur
value-light-model = léger
value-standard = standard
question-with-before = Changer un réglage, { $name } : { $after } (avant : { $before })
question-setting = Changer un réglage, { $name } : { $after }
setting-in-place = Réglage en place, { $name } : { $after }
setting-asked = Réglage demandé, { $name } : { $after }
decimal-number = { $whole },{ $fraction }
seconds-said =
    { $seconds ->
        [one] { $number } seconde
       *[other] { $number } secondes
    }
key-shift = Maj
key-space = Espace
key-enter = Entrée
key-escape = Échap
key-delete = Suppr
key-numpad = Pavé { $digit }
hours-range = de { $start } à { $end }
setting-language = langue des réponses
setting-voice-output = réponses à voix haute
setting-voice-fr = voix française
setting-voice-en = voix anglaise
setting-theme = thème
setting-profile = modèle
setting-thinking = mode réflexion
setting-input-device = micro
setting-echo-cancellation = annulation d'écho
setting-recognition-model = modèle de reconnaissance
setting-screen-reading = lecture de l'écran
setting-context-size = taille du contexte
setting-graphics = carte graphique du modèle
setting-wake-word = mot-clé « Jarvis »
setting-push-to-talk = appuyer pour parler
setting-idle-timeout-ms = attente après « Jarvis »
setting-follow-up-ms = écoute après une réponse
setting-auto-pause-ms = retour au repos
setting-quiet-hours = heures silencieuses
setting-reduced-motion = animations réduites
setting-show-telemetry = mesures CPU et GPU affichées
setting-function-bar = position de la barre des fonctions
setting-display-mode = mode d'affichage
setting-minimal-view = vue épurée
setting-shortcut-wake = raccourci de réveil
setting-shortcut-pause = raccourci de pause
setting-shortcut-stop = raccourci d'arrêt
setting-memory = mémoire de mes demandes
setting-auto-update-check = recherche des mises à jour
setting-update-channel = canal de mise à jour
calendar-create-event-step = Créer un événement
calendar-create-event-done = Événement créé
calendar-update-event-step = Modifier un événement
calendar-update-event-done = Événement modifié
calendar-delete-event-step = Supprimer un événement
calendar-delete-event-done = Événement supprimé
calendar-respond-to-event-step = Répondre à une invitation
calendar-respond-to-event-done = Réponse à l'invitation envoyée
gmail-create-draft-step = Créer un brouillon
gmail-create-draft-done = Brouillon créé
outlook-create-draft-step = Créer un brouillon
outlook-create-draft-done = Brouillon créé
outlook-send-message-step = Envoyer un mail
outlook-send-message-done = Mail envoyé
gmail-update-draft-step = Modifier un brouillon
gmail-update-draft-done = Brouillon modifié
gmail-send-message-step = Envoyer un mail
gmail-send-message-done = Mail envoyé
gmail-reply-step = Répondre à un mail
gmail-reply-done = Réponse envoyée
gmail-forward-step = Transférer un mail
gmail-forward-done = Mail transféré
gmail-create-label-step = Créer un libellé
gmail-create-label-done = Libellé créé
gmail-update-label-step = Modifier un libellé
gmail-update-label-done = Libellé modifié
gmail-create-filter-step = Créer un filtre de mails
gmail-create-filter-done = Filtre de mails créé
gmail-update-message-labels-step = Changer les libellés d'un mail
gmail-update-message-labels-done = Libellés du mail changés
gmail-label-message-step = Ajouter un libellé à un mail
gmail-label-message-done = Libellé ajouté au mail
gmail-label-thread-step = Ajouter un libellé à une conversation
gmail-label-thread-done = Libellé ajouté à la conversation
gmail-unlabel-message-step = Retirer un libellé d'un mail
gmail-unlabel-message-done = Libellé retiré du mail
gmail-unlabel-thread-step = Retirer un libellé d'une conversation
gmail-unlabel-thread-done = Libellé retiré de la conversation
gmail-mark-message-spam-step = Signaler un mail comme spam
gmail-mark-message-spam-done = Mail signalé comme spam
gmail-mark-thread-spam-step = Signaler une conversation comme spam
gmail-mark-thread-spam-done = Conversation signalée comme spam
gmail-unmark-message-spam-step = Sortir un mail des spams
gmail-unmark-message-spam-done = Mail sorti des spams
gmail-unmark-thread-spam-step = Sortir une conversation des spams
gmail-unmark-thread-spam-done = Conversation sortie des spams
gmail-trash-message-step = Mettre un mail à la corbeille
gmail-trash-message-done = Mail mis à la corbeille
gmail-trash-thread-step = Mettre une conversation à la corbeille
gmail-trash-thread-done = Conversation mise à la corbeille
gmail-untrash-message-step = Sortir un mail de la corbeille
gmail-untrash-message-done = Mail sorti de la corbeille
gmail-untrash-thread-step = Sortir une conversation de la corbeille
gmail-untrash-thread-done = Conversation sortie de la corbeille
drive-create-file-step = Créer un fichier
drive-create-file-done = Fichier créé
drive-copy-file-step = Copier un fichier
drive-copy-file-done = Fichier copié
drive-update-file-step = Modifier un fichier
drive-update-file-done = Fichier modifié
drive-share-file-step = Partager un fichier
drive-share-file-done = Fichier partagé
drive-trash-file-step = Mettre un fichier à la corbeille
drive-trash-file-done = Fichier mis à la corbeille
sheets-append-values-step = Ajouter des lignes à un tableau
sheets-append-values-done = Lignes ajoutées au tableau
sheets-update-values-step = Écrire dans un tableau
sheets-update-values-done = Cases écrites dans le tableau
sheets-update-formulas-step = Écrire des formules dans un tableau
sheets-update-formulas-done = Formules écrites dans le tableau
sheets-batch-clear-values-step = Vider des cases d'un tableau
sheets-batch-clear-values-done = Cases du tableau vidées
docs-append-to-doc-step = Ajouter du texte à un document
docs-append-to-doc-done = Texte ajouté au document
docs-replace-in-doc-step = Remplacer du texte dans un document
docs-replace-in-doc-done = Remplacement effectué dans le document
slides-add-slide-step = Ajouter une diapo à une présentation
slides-add-slide-done = Diapo ajoutée à la présentation
slides-replace-in-slides-step = Remplacer du texte dans une présentation
slides-replace-in-slides-done = Remplacement effectué dans la présentation
