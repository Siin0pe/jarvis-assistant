// The settings: their sections, the model and the voice, the listening
// commands and the memory, the permissions, the privacy page and the
// updates. Part of `texts` (JAR-284).

import type { SettingsSection } from "../nav/screen";
import type { Decision } from "../protocol/Decision";
import type { PluginPermission } from "../protocol/PluginPermission";
import type { ProfileKind } from "../protocol/ProfileKind";
import type { ShortcutAction } from "../protocol/ShortcutAction";
import type { ShortcutState } from "../protocol/ShortcutState";
import type { ValidationMode } from "../protocol/ValidationMode";
import { privacyTexts } from "./privacy";
import { UNREACHABLE } from "./shared";

export const settings = {
  settings: {
    functions: "Fonctions",
    model: "Modèle et voix",
    listening: "Écoute et mémoire",
    permissions: "Autorisations",
    updates: "Mises à jour",
    privacy: "Confidentialité",
  } satisfies Record<SettingsSection, string>,
  /** « Mises à jour » (JAR-159): the version that runs, what the core reports of the update, and the one option. */
  updates: {
    title: "Mises à jour",
    currentVersion: (version: string) => `Tu utilises la version ${version}.`,
    versionUnknown: "La version qui tourne n'est pas encore connue.",
    unknown: "L'état des mises à jour n'est pas encore connu.",
    check: "Vérifier les mises à jour",
    checking: "Recherche de mises à jour…",
    checkingHelp: "Jarvis interroge les publications GitHub du projet.",
    downloading: (version: string) => `Téléchargement de la version ${version}…`,
    downloadedOf: (done: string, total: string) => `${done} sur ${total}`,
    downloaded: (done: string) => `${done} téléchargés`,
    upToDate: "Jarvis est à jour.",
    checkedAt: (date: string) => `Dernière vérification : ${date}.`,
    readyTitle: (version: string) => `Version ${version} prête`,
    readyLine: (size: string | null) =>
      size === null ? "Téléchargée, signature vérifiée." : `Téléchargée, signature vérifiée. ${size}.`,
    install: "Redémarrer et installer",
    installing: "Installation…",
    installedTitle: (version: string) => `Version ${version} installée`,
    installedLine: "Elle tourne depuis ce démarrage.",
    failedTitle: "La mise à jour a échoué",
    unavailableTitle: "Cette version de Jarvis ne peut pas se mettre à jour",
    retry: "Réessayer",
    noNotes: "Aucune note de version.",
    releases: "Les mises à jour viennent des publications GitHub du projet.",
    allReleases: "Voir toutes les versions",
    loadingSettings: "Lecture des options…",
    settingsFailed: "Les options n'ont pas pu être lues.",
    autoCheck: "Vérifier automatiquement",
    autoCheckHelp: "Toutes les 6 heures, et à chaque démarrage.",
    refused: {
      conflict: "Les réglages ont changé entre-temps : réessaie.",
      invalid: (reason: string) => `Jarvis refuse ce réglage : ${reason}.`,
      unavailable: "Le service de mise à jour de cette version ne répond pas.",
      other: (code: string) => `Jarvis n'a pas pu le faire (${code}).`,
      unreachable: "Jarvis ne répond pas : rien n'a changé.",
    },
  },
  functions: {
    /** The full screen's chips' landmark. */
    label: "Fonctions",
    lead: "Livrées avec Jarvis et mises à jour avec lui. Désactive celles dont tu n'as pas besoin.",
    loading: "Lecture des fonctions…",
    loadFailed: "Les fonctions n'ont pas pu être lues.",
    retry: "Réessayer",
    /** Before the plugin host: the core lists no plugin and cannot switch one. */
    missing: "Les fonctions (recherche web, fichiers, documents Office, e-mails) arrivent avec le plugin hôte.",
    /** The host runs, with no plugin installed. */
    none: "Aucune fonction n'est installée.",
    anyHost: "internet",
    /** « Se connecte à api.search.brave.com », and what it reaches on the computer. */
    connects: (hosts: string, local: string[]) =>
      local.length === 0 ? `Se connecte à ${hosts}` : `Se connecte à ${hosts}, et accède à ${local.join(", ")}`,
    /** « Reste sur cet ordinateur : … ». */
    stays: (local: string[]) =>
      local.length === 0 ? "Reste sur cet ordinateur" : `Reste sur cet ordinateur : ${local.join(", ")}`,
    rights: {
      network: "internet",
      files: "tes fichiers, hors dossiers protégés",
      screen: "l'écran",
      system_commands: "des commandes système",
      office: "Word, PowerPoint et Excel",
      mail: "ta messagerie",
      agenda: "ton agenda",
      clipboard: "le texte sélectionné",
      conversation: "la conversation",
      notify: "des notifications",
    } satisfies Record<PluginPermission, string>,
    starting: "Démarrage…",
    restarting: (attempt: number) => `Redémarrage, essai ${attempt} sur 3`,
    failed: (reason: string) => `Coupée après trois plantages : ${reason}`,
    refused: {
      unknown: "Cette fonction n'existe plus.",
      unavailable: "Jarvis ne sait pas encore couper une fonction : cela arrive avec le plugin hôte.",
      other: (code: string) => `Le changement a été refusé (${code}).`,
      unreachable: "Jarvis ne répond pas : rien n'a changé.",
    },
    /** The journey opened again from the settings (JAR-269, ADR-0072 point 6). */
    restart: {
      title: "Relancer l'accueil",
      help: "Reprends le parcours du premier lancement. Tes modèles restent installés et tes choix sont déjà là.",
      action: "Relancer l'accueil",
      opening: "Ouverture de l'accueil…",
      refused: "L'accueil n'a pas pu être rouvert.",
      other: (code: string) => `L'accueil n'a pas pu être rouvert (${code}).`,
      unreachable: UNREACHABLE,
    },
  },
  theme: {
    title: "Thème clair",
    help: "Passe l'interface en tons clairs, pour les bureaux lumineux.",
    /** The core's theme could not be read: the switch waits for it. */
    unknown: "Le thème en cours n'a pas pu être lu.",
    refused: (code: string) => `Le thème n'a pas changé (${code}).`,
    unreachable: "Jarvis ne répond pas : le thème n'a pas changé.",
  },
  model: {
    title: "Modèle",
    lead: "Tout tourne sur cet ordinateur. Change à tout moment, sans redémarrer.",
    legend: "Choix du modèle",
    kinds: {
      standard: { title: "Standard", help: "Pour une carte graphique de 16 Go ou plus." },
      light: { title: "Léger", help: "Modèle plus petit, plus rapide, un peu moins précis." },
    } satisfies Record<ProfileKind, { title: string; help: string }>,
    /** A GGUF file the user brought (`profile.add`, JAR-265). */
    custom: (path: string) => `Modèle apporté : ${path}`,
    loading: "Lecture des profils…",
    loadFailed: "Les profils n'ont pas pu être lus.",
    retry: "Réessayer",
    /** Applies the card chosen with the arrow keys. */
    apply: "Utiliser ce modèle",
    /** « Mémoire graphique utilisée : 14,2 Go sur 24 ». */
    vram: (used: string, total: string) => `Mémoire graphique utilisée : ${used} Go sur ${total}`,
    restarting: "Le modèle redémarre…",
    downloading: (file: string) => `Téléchargement de ${file}`,
    stopped: "Le modèle est arrêté.",
    degraded: (reason: string) => `Le modèle répond mal : ${reason}`,
    down: (reason: string) => `Le modèle ne répond plus : ${reason}`,
    refused: {
      busy: "Un changement de modèle est déjà en cours.",
      unknown: (profile: string) => `Le profil « ${profile} » n'existe plus.`,
      other: (code: string) => `Le changement a été refusé (${code}).`,
      unreachable: "Jarvis ne répond pas : le modèle n'a pas changé.",
    },
  },
  voice: {
    title: "Voix",
    wakeWord: "Réveiller Jarvis en disant son nom",
    voiceOutput: "Réponses à voix haute",
    sensitivity: "Sensibilité du réveil",
    /**
     * The slider's value for a screen reader: the core's own setting, 0 to
     * 100 (`wakeThreshold`), never the score it stands for (JAR-130).
     */
    sensitivityValue: (setting: number) =>
      setting === 0 ? "0 sur 100 : Jarvis ne se réveille plus à son nom" : `${setting} sur 100, plus haut se réveille plus facilement`,
    sensitivityOff: "Le réveil par le nom est coupé : le raccourci réveille toujours Jarvis.",
    voice: "Voix de Jarvis",
    /** A voice of `models.lock` whose model is not downloaded. */
    toDownload: (name: string) => `${name} (à télécharger)`,
    /** A voice the settings name but the core no longer lists. */
    absentVoice: (id: string) => `${id} (absente)`,
    noVoice: "Aucune voix pour cette langue : les réponses restent écrites.",
    voicesFailed: "Les voix n'ont pas pu être lues.",
    testing: "Jarvis dit une phrase avec cette voix.",
    testRefused: (reason: string) => `Test impossible : ${reason}`,
    testUnreachable: "Jarvis ne répond pas : la voix n'a pas été testée.",
    microphone: "Micro",
    systemMicrophone: "Micro du système",
    /** A microphone the system uses by default. */
    defaultDevice: (name: string) => `${name} (par défaut)`,
    /** A microphone the settings name but the system no longer lists. */
    absentDevice: (id: string) => `${id} (absent)`,
    noMicrophone: "Aucun micro trouvé : Jarvis suit celui du système dès qu'il en voit un.",
    /** `audio.devices` was refused or did not answer: the list is unknown (JAR-247). */
    devicesFailed: "Les micros n'ont pas pu être lus.",
    test: "Tester la voix",
    loading: "Lecture des réglages…",
    loadFailed: "Les réglages n'ont pas pu être lus.",
    retry: "Réessayer",
    refused: {
      conflict: "Les réglages ont changé ailleurs entre-temps : relis-les et recommence.",
      invalid: (reason: string) => `Réglage refusé : ${reason}`,
      other: (code: string) => `Le changement a été refusé (${code}).`,
      unreachable: "Jarvis ne répond pas : le réglage n'a pas changé.",
    },
  },
  listening: {
    title: "Écoute",
    lead: "Jarvis n'écoute que quand tu l'appelles. Les personnes qui parlent autour de toi sont ignorées.",
    commands: {
      wake: { say: "« Jarvis »", help: "Ouvre une conversation, ou reprend celle en pause." },
      pause: { say: "« Jarvis, pause »", help: "Arrête d'écouter et garde la conversation en cours." },
      stop: { say: "« Jarvis, stop »", help: "Arrête d'écouter et ferme la conversation." },
    } satisfies Record<ShortcutAction, { say: string; help: string }>,
    /** The keys of a command, read by a screen reader: « Raccourci : Ctrl + Espace ». */
    keys: (keys: string) => `Raccourci : ${keys}`,
    noKeys: "Aucun raccourci",
    edit: "Modifier",
    /** The edit button, read by a screen reader. */
    editLabel: (say: string) => `Modifier le raccourci de ${say}`,
    cancel: "Annuler",
    recording: "Appuie sur les touches voulues, Échap pour annuler.",
    sending: "Enregistrement…",
    loading: "Lecture des raccourcis…",
    loadFailed: "Les raccourcis n'ont pas pu être lus.",
    retry: "Réessayer",
    changed: (say: string, keys: string) => `Le raccourci de ${say} est maintenant ${keys}.`,
    state: {
      invalid: "Ces touches ne sont pas valables : ce raccourci ne marche pas.",
      refused: "Une autre application ou le système a déjà ces touches : ce raccourci ne marche pas.",
      unavailable: "Ce système ne permet pas les raccourcis globaux (par exemple sous Wayland).",
    } satisfies Record<Exclude<ShortcutState, "active">, string>,
    refused: {
      invalid: (keys: string, superKey: string) =>
        `${keys} : ces touches ne sont pas valables. Il faut Ctrl, Alt ou ${superKey} avec une autre touche, et pas Ctrl + Alt avec une lettre ou un chiffre, qui tape un caractère.`,
      inUse: (keys: string, say: string) => `${keys} : ces touches sont déjà celles de ${say}.`,
      system: (keys: string) => `${keys} : une autre application ou le système a déjà ces touches.`,
      unavailable: "Ce système ne permet pas les raccourcis globaux : les touches n'ont pas changé.",
      other: (code: string) => `Le changement a été refusé (${code}).`,
      unreachable: "Jarvis ne répond pas : le raccourci n'a pas changé.",
    },
    autoPause: {
      label: "Pause automatique sans échange depuis",
      seconds: (n: number) => (n === 1 ? "1 seconde" : `${n.toLocaleString("fr-FR")} secondes`),
      minutes: (n: number) => (n === 1 ? "1 minute" : `${n} minutes`),
      mixed: (minutes: number, seconds: number) => `${minutes} min ${seconds} s`,
      conflict: "Les réglages ont changé entre-temps : relis la valeur et choisis de nouveau.",
      invalid: (reason: string) => `La valeur a été refusée : ${reason}`,
      other: (code: string) => `Le changement a été refusé (${code}).`,
      unreachable: "Jarvis ne répond pas : la pause automatique n'a pas changé.",
      loadFailed: "Les réglages n'ont pas pu être lus.",
    },
  },
  memory: {
    title: "Mémoire",
    lead: "Ce que Jarvis retient d'une conversation à l'autre. Tout reste sur cet ordinateur.",
    /** « Se souvenir de mes demandes » (`CoreSettings::memory`, EF-29). */
    remember: "Se souvenir de mes demandes",
    turnedOn: "Jarvis se souviendra de tes demandes.",
    turnedOff: "Jarvis ne retiendra plus tes demandes ; les souvenirs déjà gardés restent ci-dessous.",
    /** When an item was remembered: « Retenu le 28 novembre ». */
    remembered: (day: string) => `Retenu le ${day}`,
    forget: "Oublier",
    /** Names the button for a screen reader, with the item's text. */
    forgetThis: (content: string) => `Oublier le souvenir : ${content}`,
    /** The items listed, against the total the core gives. */
    shown: (shown: number, total: number) =>
      `${shown} souvenir${shown > 1 ? "s" : ""} affiché${shown > 1 ? "s" : ""} sur ${total}`,
    more: "Afficher plus",
    loading: "Lecture des souvenirs…",
    loadingMore: "Chargement des souvenirs plus anciens…",
    loadFailed: "Les souvenirs n'ont pas pu être lus.",
    moreFailed: "Les souvenirs plus anciens n'ont pas pu être chargés.",
    retry: "Réessayer",
    empty: "Aucun souvenir pour l'instant. Jarvis garde les demandes de tes conversations passées quand « Se souvenir de mes demandes » est activé.",
    forgotten: "Souvenir oublié.",
    cleared: "Tous les souvenirs sont effacés.",
    clearAll: "Tout effacer",
    clearQuestion: (total: number) =>
      `${total > 1 ? `Effacer les ${total} souvenirs` : "Effacer ce souvenir"} ? Ce n'est pas réversible.`,
    clearConfirm: "Effacer définitivement",
    cancel: "Annuler",
    settingLoadFailed: "Les réglages n'ont pas pu être lus.",
    conflict: "Les réglages ont changé entre-temps : « Se souvenir de mes demandes » n'a pas changé.",
    refused: {
      unavailable: "La mémoire ne peut pas être modifiée pour l'instant.",
      gone: "Ce souvenir n'existe plus.",
      invalid: (reason: string) => `Le réglage a été refusé : ${reason}`,
      other: (code: string) => `Jarvis n'a pas pu le faire (${code}).`,
      unreachable: "Jarvis ne répond pas : rien n'a changé.",
    },
  },
  permissions: {
    rulesTitle: "Autorisations",
    rulesLead: "Ce que Jarvis fait sans te demander. Un « Toujours autoriser » vaut pour une valeur précise, jamais pour tout un outil qui demande confirmation.",
    validationLabel: "Jarvis te demande avant",
    validation: {
      off: "Jamais (déconseillé)",
      sensitive: "Suppression, commande, mail, invitation",
      actions: "Toute action qui change quelque chose",
      all: "Chaque outil, même pour lire",
    } satisfies Record<ValidationMode, string>,
    offWarning: "Sans validation, Jarvis supprime, envoie et lance des commandes sans te demander, même quand un texte lu sur le web ou dans un mail le pousse à le faire. Les dossiers protégés restent demandés à chaque fois.",
    offConfirm: "Couper les validations",
    offCancel: "Garder les validations",
    rulesListTitle: "Règles enregistrées",
    rulesEmpty: "Aucune règle : Jarvis demande à chaque fois que la validation le prévoit.",
    effects: {
      allow: "Toujours autorisé",
      deny: "Toujours refusé",
      ask: "Toujours demandé",
    } satisfies Record<Decision, string>,
    /** A rule on every call of a tool. */
    wholeTool: "Tous les appels de cet outil",
    /** « mail.send, valeur de /to ». */
    ruleDetail: (tool: string, argument: string) => `${tool}, valeur de ${argument}`,
    remove: "Retirer",
    /** Names the button for a screen reader: « Retirer la règle paul@… ». */
    removeRule: (what: string) => `Retirer la règle ${what}`,
    removeFolder: (folder: string) => `Retirer le dossier ${folder}`,
    removed: (what: string) => `Règle retirée : ${what}.`,
    foldersTitle: "Dossiers",
    foldersLead: "Jarvis ne touche à ces dossiers qu'avec ton accord, ou jamais.",
    forbiddenTitle: "Interdits",
    forbiddenHelp: "Refusés sans question, quoi que disent les règles et la validation.",
    forbiddenEmpty: "Aucun dossier interdit.",
    forbiddenField: "Dossier à interdire",
    forbiddenPlaceholder: "Par exemple D:\\Banque",
    forbiddenAdd: "Interdire",
    forbiddenAdded: (folder: string) => `Dossier interdit : ${folder}.`,
    forbiddenRemoved: (folder: string) => `Dossier de nouveau permis : ${folder}.`,
    alreadyListed: "Ce dossier est déjà interdit.",
    protectedTitle: "Protégés",
    protectedHelp: "Jarvis demande à chaque fois, pour cet accès seulement, même sans validation.",
    protectedEmpty: "Aucun dossier protégé.",
    dataTitle: "Données de Jarvis",
    dataHelp: "Toujours refusé : ses réglages et ses autorisations y sont. Aucune réponse ne l'ouvre.",
    loading: "Lecture des autorisations…",
    loadFailed: "Les autorisations n'ont pas pu être lues.",
    retry: "Réessayer",
    saved: "Enregistré.",
    refused: {
      conflict: "Les autorisations ont changé entre-temps (une réponse « Toujours autoriser », par exemple) : voici les nouvelles, recommence si besoin.",
      stale: "Les autorisations ont changé entre-temps et n'ont pas pu être relues : rien n'a changé, rouvre cette page.",
      invalid: (reason: string) => `Refusé par Jarvis : ${reason}`,
      other: (code: string) => `Le changement a été refusé (${code}).`,
      unreachable: "Jarvis ne répond pas : rien n'a changé.",
    },
  },
  privacy: privacyTexts,
  /** A settings section whose core does not exist yet: what is missing, and its ticket. */
  missingTitle: "Pas encore disponible",
} as const;
