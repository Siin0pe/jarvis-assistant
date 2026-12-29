# Catalogue Fluent (ADR-0175) : le menu et l'infobulle de la barre système, les
# notifications de la coquille et la fenêtre d'échec de démarrage.

## Barre système
tray-install = Redémarrer et installer
tray-open = Ouvrir Jarvis
tray-orb = Passer en mode orbe
tray-settings = Réglages
tray-quit = Quitter Jarvis
tray-listen-active = Mettre l'écoute en pause
tray-listen-paused = Reprendre l'écoute
tray-listen-idle = Écouter
tray-tooltip-active = Jarvis · à l'écoute
tray-tooltip-paused = Jarvis · écoute en pause
tray-tooltip-idle = Jarvis · au repos

## Raccourcis
shortcut-refused = Le raccourci { $keys } ({ $what }) est pris par une autre application ou par le système : choisis-en un autre dans les réglages.
shortcut-invalid = Le raccourci { $keys } ({ $what }) n'est pas valable : choisis-en un autre dans les réglages.
shortcut-not-recorded = Le raccourci { $keys } marche, mais il sera perdu au prochain démarrage.
shortcut-action-wake = réveiller Jarvis
shortcut-action-pause = mettre en pause
shortcut-action-stop = arrêter la conversation
shortcut-key-shift = Maj
shortcut-key-space = Espace

## Autorisations
permission-value-rules-intro = Je ne lis plus les règles sur une valeur.
permission-value-rules-blocked = Outils bloqués : { $tools }.
permission-value-rules-ignored = Autorisations oubliées : { $tools }.
permission-value-rules-fix = Règle-les dans Fonctions ; un outil absent de cette page se corrige dans permissions.toml, Jarvis fermé.

## Fonctions
plugin-refused = Je n'ai pas pu charger la fonction du dossier { $folder }.
plugin-none = Je n'ai pas pu lire le dossier des fonctions.

## Échec de démarrage
start-failure-title = Jarvis n'a pas pu démarrer
start-failure-fix-toml = Corrige la ligne indiquée ci-dessous, puis relance Jarvis.
start-failure-restart = Relance Jarvis. Si l'erreur revient, réinstalle-le.
start-failure-detail = Détail :

## Programme MCP local
local-program-title = Ajouter ce programme ?
local-program-intro = Jarvis va lancer ce programme sur ton ordinateur :
local-program-warning = Ses outils demanderont ton accord à chaque action. Mets les clés dans les variables, jamais dans les arguments.
local-program-allow = Ajouter
local-program-cancel = Annuler

## Image collée
save-image = Enregistrer l'image à joindre
