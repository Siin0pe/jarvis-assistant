// The settings: their sections, the model and the voice, the listening
// commands and the memory, the permissions, the privacy page and the
// updates. Part of `texts`.

import type { SettingsSection } from "../nav/screen";
import type { Decision } from "../protocol/Decision";
import type { DisplayMode } from "../protocol/DisplayMode";
import type { FunctionBar } from "../protocol/FunctionBar";
import type { ModelsFolderFailure } from "../protocol/ModelsFolderFailure";
import type { RecognitionModel } from "../protocol/RecognitionModel";
import type { GraphicsChoice } from "../protocol/GraphicsChoice";
import type { ScreenReading } from "../protocol/ScreenReading";
import type { ContextSize } from "../protocol/ContextSize";
import type { ShortcutAction } from "../protocol/ShortcutAction";
import type { ShortcutState } from "../protocol/ShortcutState";
import { connectionTexts } from "./connections";
import { pluginTexts } from "./plugins";
import { privacyTexts } from "./privacy";

export const settings = {
  settings: {
    functions: "Fonctions",
    general: "Général",
    display: "Affichage",
    model: "Modèle et voix",
    listening: "Écoute et mémoire",
    updates: "Mises à jour",
    privacy: "Confidentialité",
  } satisfies Record<SettingsSection, string>,
  /** « Mises à jour »: the version that runs, what the core reports of the update, and the one option. */
  updates: {
    title: "Mises à jour",
    currentVersion: (version: string) => `Version ${version}`,
    versionUnknown: "La version qui tourne n'est pas encore connue.",
    unknown: "L'état des mises à jour n'est pas encore connu.",
    check: "Vérifier les mises à jour",
    checking: "Recherche de mises à jour…",
    downloading: (version: string) => `Téléchargement de la version ${version}…`,
    downloadedOf: (done: string, total: string) => `${done} sur ${total}`,
    downloaded: (done: string) => `${done} téléchargés`,
    upToDate: "Jarvis est à jour.",
    checkedAt: (date: string) => `Dernière vérification : ${date}.`,
    readyTitle: (version: string) => `Version ${version} prête`,
    install: "Redémarrer et installer",
    installing: "Installation…",
    installedTitle: (version: string) => `Version ${version} installée`,
    failedTitle: "La mise à jour a échoué",
    failedLine: "Vérifie ta connexion, puis réessaie.",
    unavailableTitle: "Cette version de Jarvis ne peut pas se mettre à jour",
    retry: "Réessayer",
    noNotes: "Aucune note de version.",
    allReleases: "Voir toutes les versions",
    loadingSettings: "Lecture des options…",
    settingsFailed: "Jarvis n'a pas pu lire les options.",
    autoCheck: "Vérifier automatiquement",
    refused: {
      conflict: "Les réglages ont changé entre-temps : réessaie.",
      invalid: "Jarvis refuse ce réglage.",
      unavailable: "Le service de mise à jour ne répond pas.",
      other: "Jarvis n'a pas pu le faire. Réessaie dans un instant.",
      unreachable: "Jarvis ne répond pas : rien n'a changé.",
    },
  },
  ...pluginTexts,
  ...connectionTexts,
  functionBar: {
    title: "Barre des fonctions",
    sides: { left: "À gauche", top: "En haut", right: "À droite" } satisfies Record<FunctionBar, string>,
    /** The settings could not be read: the list waits for them. */
    unknown: "Jarvis n'a pas pu lire la place de la barre.",
    refused: {
      conflict: "Les réglages ont changé entre-temps : choisis de nouveau.",
      other: "La barre n'a pas bougé. Réessaie dans un instant.",
      unreachable: "Jarvis ne répond pas : la barre n'a pas bougé.",
    },
  },
  /** « Affichage »: how the main window takes the screen. */
  display: {
    upcoming: {
      title: "Prochain rappel ou événement sous la date",
      help: "Désactive-le si ton écran est partagé.",
      calendarNote: "L'agenda ne s'affiche que si list_events est réglé sur « Toujours » dans Fonctions.",
    },
    mode: {
      title: "Mode",
      names: {
        fullscreen: "Plein écran",
        borderless: "Plein écran fenêtré",
        windowed: "Fenêtré",
      } satisfies Record<DisplayMode, string>,
      help: {
        fullscreen: "Jarvis occupe tout l'écran, barre des tâches comprise.",
        borderless: "Jarvis occupe l'écran et laisse la barre des tâches visible.",
        windowed: "Jarvis s'ouvre dans une fenêtre que tu peux déplacer et redimensionner.",
      } satisfies Record<DisplayMode, string>,
    },
    screen: {
      title: "Écran",
      primary: (size: string | null) => (size === null ? "Écran principal" : `Écran principal · ${size}`),
      /** Another screen, by its place from left to right. */
      numbered: (place: number, size: string) => `Écran ${place} · ${size}`,
      /** A chosen screen no longer found: unplugged, or named anew by the system. */
      missing: "Écran introuvable",
      missingHelp: "Jarvis s'affiche sur l'écran principal. Rebranche l'écran choisi, ou choisis-en un autre.",
      alone: "Un seul écran est branché.",
    },
    resolution: {
      title: "Résolution",
      own: (size: string) => `Celle de l'écran · ${size}`,
      help: "Une résolution plus petite agrandit tout dans Jarvis. Tes autres applications ne changent pas.",
    },
    windowSize: {
      title: "Taille de la fenêtre",
      own: "Taille par défaut",
      help: "Jarvis reprend cette taille à chaque démarrage.",
    },
    /** The settings could not be read: the list waits for them. */
    unknown: "Jarvis n'a pas pu lire les réglages d'affichage.",
    /** The screens could not be read: their rows are left out. */
    screensUnknown: "Jarvis n'a pas pu lire tes écrans : tu peux seulement choisir le mode.",
    refused: {
      conflict: "Les réglages ont changé entre-temps : choisis de nouveau.",
      other: "L'affichage n'a pas changé. Réessaie dans un instant.",
      unreachable: "Jarvis ne répond pas : l'affichage n'a pas changé.",
    },
  },
  theme: {
    title: "Thème clair",
    /** The core's theme could not be read: the switch waits for it. */
    unknown: "Jarvis n'a pas pu lire le thème en cours.",
    refused: "Le thème n'a pas changé. Réessaie dans un instant.",
    unreachable: "Jarvis ne répond pas : le thème n'a pas changé.",
  },
  model: {
    title: "Modèle",
    legend: "Choix du modèle",
    /** A GGUF file the user brought (`profile.add`). */
    custom: "Ton modèle",
    /** A catalogue profile shown before the catalogue list has arrived. */
    local: "Modèle local",
    loading: "Lecture des modèles…",
    loadFailed: "Jarvis n'a pas pu lire les modèles.",
    retry: "Réessayer",
    /** Applies the card chosen with the arrow keys. */
    apply: "Utiliser ce modèle",
    /** The new profile's files are not listed yet (list cleared, or another download finishing). */
    checking: "Vérification…",
    restarting: "Chargement du modèle…",
    downloading: "Téléchargement du modèle…",
    stopped: "Le modèle est arrêté.",
    degraded: "Le modèle répond mal.",
    down: "Le modèle ne répond plus : choisis-en un autre, ou relance Jarvis.",
    refused: {
      busy: "Un changement de modèle est déjà en cours.",
      unknown: (profile: string) => `Le modèle « ${profile} » n'existe plus.`,
      other: "Le changement n'a pas pu se faire. Réessaie dans un instant.",
      unreachable: "Jarvis ne répond pas : le modèle n'a pas changé.",
    },
  },
  /** « Dossier des modèles » (`modelsFolder.*`, ADR-0128): where the models live and moving them. */
  modelsFolder: {
    title: "Dossier des modèles",
    loading: "Lecture du dossier des modèles…",
    loadFailed: "Jarvis n'a pas pu lire le dossier des modèles.",
    retry: "Réessayer",
    open: "Ouvrir",
    openFailed: "Jarvis n'a pas pu ouvrir le dossier.",
    move: "Déplacer",
    other: "Autre dossier",
    default: "Dossier par défaut",
    pickTitle: "Choisir le dossier des modèles",
    /** « Taille : 12,4 Go. Libre sur le disque : 310,2 Go. » */
    size: (size: string, free: string | null) =>
      free === null ? `Taille : ${size}.` : `Taille : ${size}. Libre sur le disque : ${free}.`,
    /** « 12,4 Go nécessaires, 310,2 Go libres. » */
    places: (needed: string, free: string | null) =>
      free === null ? `${needed} nécessaires.` : `${needed} nécessaires, ${free} libres.`,
    missing: "Le dossier des modèles est introuvable. Branche le disque ou choisis un autre dossier.",
    moving: (destination: string) => `Déplacement vers ${destination}…`,
    progress: (done: string, total: string) => `${done} sur ${total}`,
    cancel: "Annuler",
    cancelFailed: "Jarvis n'a pas pu annuler le déplacement.",
    restarting: "Jarvis redémarre sur le nouveau dossier…",
    cancelled: "Déplacement annulé. Les modèles restent dans le dossier actuel.",
    failed: "Le déplacement n'a pas abouti. Les modèles restent dans le dossier actuel.",
    failures: {
      busy: "Un autre déplacement ou l'outil des modèles utilise déjà ce dossier. Réessaie dans un instant.",
      invalid: "Choisis un dossier sur le disque, pas un chemin relatif.",
      current: "Les modèles sont déjà dans ce dossier.",
      protected: "Choisis un dossier hors de Jarvis et de ses données.",
      read_only: "Jarvis ne peut pas écrire dans ce dossier.",
      disk_full: "Il n'y a pas assez de place sur ce disque.",
      conflict: "Ce dossier contient déjà des fichiers différents : Jarvis ne les écrase pas.",
      symlink: "Un lien symbolique bloque le déplacement.",
      verify: "La copie n'a pas pu être vérifiée.",
      store: "Jarvis n'a pas pu enregistrer le nouveau dossier : rien n'a changé.",
      folder: "Jarvis n'a pas pu lire ou écrire le dossier.",
      other: "Jarvis n'a pas pu déplacer les modèles. Réessaie dans un instant.",
    } satisfies Record<ModelsFolderFailure, string>,
    refused: "Jarvis n'a pas pu le faire. Réessaie dans un instant.",
    unreachable: "Jarvis ne répond pas : le dossier n'a pas changé.",
  },
  /** « Lecture de l'écran » (`CoreSettings::screenReading`, ADR-0117): projector on the GPU. */
  screenReading: {
    title: "Lecture de l'écran",
    choices: {
      fast: { title: "Rapide", help: "Moins de jetons visuels. Un petit chiffre peut être mal lu." },
      precise: { title: "Précise", help: "Environ 2 s par écran sur la carte graphique. Lit les petits chiffres." },
    } satisfies Record<ScreenReading, { title: string; help: string }>,
    /** Applies the choice moved with the arrow keys. */
    apply: "Utiliser cette lecture",
    conflict: "Les réglages ont changé entre-temps : choisis de nouveau.",
    other: "Le changement n'a pas pu se faire. Réessaie dans un instant.",
    unreachable: "Jarvis ne répond pas : la lecture de l'écran n'a pas changé.",
  },
  /** « Contexte » (`CoreSettings::contextSize`): what the model holds at once. */
  contextSize: {
    title: "Contexte",
    intro: "Ce que le modèle garde en tête : la conversation et les documents.",
    choices: {
      automatic: { title: "Automatique", help: "128k si la carte graphique a la place, sinon 32k." },
      "32k": { title: "32k", help: "La taille la plus légère pour la carte graphique." },
      "128k": {
        title: "128k",
        help: "Garde plus de conversation. Si la carte n'a pas la place, les réponses ralentissent.",
      },
      "256k": {
        title: "256k",
        help: "Lit les plus longs documents. Si la carte n'a pas la place, les réponses ralentissent.",
      },
    } satisfies Record<ContextSize, { title: string; help: string }>,
    /** The size the running model was launched with, in thousands of tokens (« 128k »). */
    used: (tokens: number) => `Taille utilisée : ${Math.round(tokens / 1024)}k.`,
    /** A model the user brought is not sized by this setting. */
    brought: "Un modèle que tu apportes garde 32k.",
    /** Applies the choice moved with the arrow keys. */
    apply: "Utiliser cette taille",
    conflict: "Les réglages ont changé entre-temps : choisis de nouveau.",
    other: "Le changement n'a pas pu se faire. Réessaie dans un instant.",
    unreachable: "Jarvis ne répond pas : le contexte n'a pas changé.",
  },
  /** « Carte graphique » (`CoreSettings::graphics`, ADR-0125): what the model runs on. */
  graphics: {
    title: "Carte graphique",
    choices: {
      automatic: { title: "Automatique", help: "La carte qui a le plus de mémoire. CUDA passe avant Vulkan sur une même carte." },
      cuda: { title: "CUDA", help: "Une carte NVIDIA. Sans carte compatible, Jarvis choisit comme en Automatique." },
      vulkan: { title: "Vulkan", help: "Une carte AMD, Intel ou NVIDIA. Sans carte compatible, Jarvis choisit comme en Automatique." },
      processor: { title: "Processeur", help: "Sans carte graphique. Les réponses sont plus lentes." },
    } satisfies Record<GraphicsChoice, { title: string; help: string }>,
    /** Applies the choice moved with the arrow keys. */
    apply: "Utiliser ce choix",
    conflict: "Les réglages ont changé entre-temps : choisis de nouveau.",
    other: "Le changement n'a pas pu se faire. Réessaie dans un instant.",
    unreachable: "Jarvis ne répond pas : la carte graphique n'a pas changé.",
  },
  voice: {
    title: "Voix",
    wakeWord: "Réveiller Jarvis en disant son nom",
    voiceOutput: "Réponses à voix haute",
    /** Waking on the name is off: nothing is transcribed at rest. */
    wakeWordOff: "Le raccourci réveille toujours Jarvis.",
    /** Push to talk is on: the name wakes nobody. */
    wakeWordPushToTalk: "Sans effet quand « Appuyer pour parler » est activé.",
    pushToTalk: "Appuyer pour parler",
    pushToTalkHelp: "Jarvis n'écoute que si tu maintiens Espace ou le bouton du plein écran.",
    voice: "Voix de Jarvis",
    /** The voice in use while its model downloads. */
    downloading: (name: string) => `${name} (en téléchargement)`,
    noVoice: "Aucune voix pour cette langue : les réponses restent écrites.",
    voicesFailed: "Jarvis n'a pas pu lire les voix.",
    testRefused: "Jarvis n'a pas pu tester la voix.",
    /** `voice.test` while Jarvis answers. */
    testBusy: "Jarvis répond encore : réessaie après sa réponse.",
    testUnreachable: "Jarvis ne répond pas : la voix n'a pas été testée.",
    /** The voice to test is not downloaded and the HUD has no sample of it. */
    testNotDownloaded: "Cette voix n'est pas encore téléchargée.",
    microphone: "Micro",
    systemMicrophone: "Micro du système",
    /** A microphone the system uses by default. */
    defaultDevice: (name: string) => `${name} (par défaut)`,
    /** A microphone the settings name but the system no longer lists. */
    absentDevice: (id: string) => `${id} (absent)`,
    noMicrophone: "Aucun micro trouvé : branches-en un.",
    /** A noise suppressor reshapes the voice on the microphone in use. */
    processed: "Ce micro filtre ta voix et Jarvis l'entend mal.",
    /** Switches to the direct microphone, named. */
    useDirect: (name: string) => `Utiliser ${name}`,
    /** `audio.devices` was refused or did not answer: the list is unknown. */
    devicesFailed: "Jarvis n'a pas pu lire les micros.",
    test: "Tester la voix",
    /** The test of the voice was accepted, or its sample plays. */
    testStarted: "Essai lancé : Jarvis dit une phrase avec cette voix.",
    loading: "Lecture des réglages…",
    loadFailed: "Jarvis n'a pas pu lire les réglages.",
    retry: "Réessayer",
    refused: {
      conflict: "Les réglages ont changé entre-temps : recommence.",
      invalid: "Jarvis refuse ce réglage.",
      other: "Le changement n'a pas pu se faire. Réessaie dans un instant.",
      unreachable: "Jarvis ne répond pas : le réglage n'a pas changé.",
    },
  },
  listening: {
    title: "Écoute",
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
    loadFailed: "Jarvis n'a pas pu lire les raccourcis.",
    retry: "Réessayer",
    changed: (say: string, keys: string) => `Le raccourci de ${say} est maintenant ${keys}.`,
    state: {
      invalid: "Ces touches ne sont pas valables : ce raccourci ne marche pas.",
      refused: "Ces touches sont déjà prises : ce raccourci ne marche pas.",
      unavailable: "Les raccourcis ne marchent pas sur ce système.",
    } satisfies Record<Exclude<ShortcutState, "active">, string>,
    refused: {
      invalid: (keys: string, superKey: string) =>
        `${keys} : ajoute Ctrl, Alt ou ${superKey} à une autre touche.`,
      inUse: (keys: string, say: string) => `${keys} : ces touches sont déjà celles de ${say}.`,
      system: (keys: string) => `${keys} : ces touches sont déjà prises.`,
      unavailable: "Ce système n'accepte pas les raccourcis globaux.",
      other: "Le changement n'a pas pu se faire. Réessaie dans un instant.",
      unreachable: "Jarvis ne répond pas : le raccourci n'a pas changé.",
    },
    autoPause: {
      label: "Retour au repos sans échange depuis",
      seconds: (n: number) => (n === 1 ? "1 seconde" : `${n.toLocaleString("fr-FR")} secondes`),
      minutes: (n: number) => (n === 1 ? "1 minute" : `${n} minutes`),
      mixed: (minutes: number, seconds: number) => `${minutes} min ${seconds} s`,
      conflict: "Les réglages ont changé entre-temps : choisis de nouveau.",
      invalid: "Jarvis refuse cette durée : choisis-en une autre.",
      other: "Le changement n'a pas pu se faire. Réessaie dans un instant.",
      unreachable: "Jarvis ne répond pas : le retour au repos n'a pas changé.",
      loadFailed: "Jarvis n'a pas pu lire les réglages.",
    },
  },
  /** « Modèle de reconnaissance » (`CoreSettings::recognitionModel`, ADR-0100). */
  recognition: {
    label: "Modèle de reconnaissance",
    help: "Le moyen et le lourd relisent chaque demande : Jarvis te comprend mieux, répond un peu plus tard et prend plus de mémoire.",
    models: {
      light: "Léger",
      medium: "Moyen",
      heavy: "Lourd",
    } satisfies Record<RecognitionModel, string>,
    /** What each model downloads beside the light one, which every install holds. */
    sizes: {
      light: null,
      medium: "150 Mo",
      heavy: "490 Mo",
    } satisfies Record<RecognitionModel, string | null>,
    /** A model not downloaded yet: « Lourd (490 Mo à télécharger) ». */
    toDownload: (name: string, size: string) => `${name} (${size} à télécharger)`,
    /** The model recommended for the processor (ADR-0114): « Moyen (150 Mo à télécharger) · recommandé ». */
    recommended: (label: string) => `${label} · recommandé`,
    /** The model chosen while it downloads: « Lourd (en cours) ». */
    inProgress: (name: string) => `${name} (en cours)`,
    downloading: (percent: number) => `Téléchargement du modèle : ${percent} %. Le modèle léger écoute en attendant.`,
    downloadFailed: "Le téléchargement du modèle a échoué. Le modèle léger écoute en attendant.",
    conflict: "Les réglages ont changé entre-temps : choisis de nouveau.",
    other: "Le changement n'a pas pu se faire. Réessaie dans un instant.",
    unreachable: "Jarvis ne répond pas : le modèle n'a pas changé.",
  },
  memory: {
    title: "Mémoire",
    /** « Retenir tes demandes » (`CoreSettings::memory`, EF-29). */
    remember: "Retenir tes demandes",
    /** Said once « Retenir tes demandes » is turned off. */
    turnedOff: "Les souvenirs gardés restent ci-dessous.",
    /** When an item was remembered: « Retenu le 28 novembre ». */
    remembered: (day: string) => `Retenu le ${day}`,
    edit: "Modifier",
    /** Names the button for a screen reader, with the item's text. */
    editThis: (content: string) => `Modifier le souvenir : ${content}`,
    /** Names the field that takes the text's place. */
    editField: "Texte du souvenir",
    save: "Enregistrer",
    corrected: "Souvenir modifié.",
    forget: "Oublier",
    /** Names the button for a screen reader, with the item's text. */
    forgetThis: (content: string) => `Oublier le souvenir : ${content}`,
    /** The items listed, against the total the core gives. */
    shown: (shown: number, total: number) =>
      `${shown} souvenir${shown > 1 ? "s" : ""} affiché${shown > 1 ? "s" : ""} sur ${total}`,
    more: "Afficher plus",
    loading: "Lecture des souvenirs…",
    loadingMore: "Chargement des souvenirs plus anciens…",
    loadFailed: "Jarvis n'a pas pu lire les souvenirs.",
    moreFailed: "Jarvis n'a pas pu charger les souvenirs plus anciens.",
    retry: "Réessayer",
    empty: "Aucun souvenir pour l'instant.",
    forgotten: "Souvenir oublié.",
    cleared: "Tous les souvenirs sont effacés.",
    clearAll: "Tout effacer",
    clearQuestion: (total: number) =>
      `${total > 1 ? `Effacer les ${total} souvenirs` : "Effacer ce souvenir"} ? C'est irréversible.`,
    clearConfirm: "Effacer définitivement",
    cancel: "Annuler",
    settingLoadFailed: "Jarvis n'a pas pu lire les réglages.",
    conflict: "Les réglages ont changé entre-temps : recommence.",
    refused: {
      unavailable: "La mémoire ne peut pas être modifiée pour l'instant.",
      gone: "Ce souvenir n'existe plus.",
      exists: "Jarvis retient déjà ce texte dans un autre souvenir.",
      invalid: "Jarvis refuse ce réglage.",
      other: "Jarvis n'a pas pu le faire. Réessaie dans un instant.",
      unreachable: "Jarvis ne répond pas : rien n'a changé.",
    },
  },
  permissions: {
    effects: {
      allow: "Toujours autorisé",
      deny: "Toujours refusé",
      ask: "Toujours demandé",
    } satisfies Record<Decision, string>,
    /** A rule of a tool on one value: « Toujours autorisé pour D:\Projets ». */
    valueRule: (effect: string, value: string) => `${effect} pour ${value}`,
    remove: "Retirer",
    /** Names the button for a screen reader: « Retirer la règle paul@… ». */
    removeRule: (what: string) => `Retirer la règle ${what}`,
    removeFolder: (folder: string) => `Retirer le dossier ${folder}`,
    removed: (what: string) => `Règle retirée : ${what}.`,
    foldersTitle: "Accès aux dossiers",
    forbiddenTitle: "Interdits",
    forbiddenHelp: "Toujours refusés.",
    forbiddenEmpty: "Aucun dossier interdit.",
    forbiddenField: "Dossier à interdire",
    forbiddenPlaceholder: "Par exemple D:\\Banque",
    forbiddenAdd: "Interdire",
    forbiddenAdded: (folder: string) => `Dossier interdit : ${folder}.`,
    forbiddenRemoved: (folder: string) => `Dossier de nouveau permis : ${folder}.`,
    alreadyListed: "Ce dossier est déjà interdit.",
    protectedTitle: "Protégés",
    protectedHelp: "Jarvis demande à chaque fois.",
    protectedEmpty: "Aucun dossier protégé.",
    dataTitle: "Données de Jarvis",
    dataHelp: "Toujours refusé.",
    loading: "Lecture des autorisations…",
    loadFailed: "Jarvis n'a pas pu lire les autorisations.",
    retry: "Réessayer",
    refused: {
      conflict: "Les autorisations ont changé entre-temps. Recommence.",
      stale: "Les autorisations ont changé entre-temps : rouvre cette page.",
      invalid: "Jarvis refuse ce changement.",
      other: "Le changement n'a pas pu se faire. Réessaie dans un instant.",
      unreachable: "Jarvis ne répond pas : rien n'a changé.",
    },
  },
  privacy: privacyTexts,
} as const;
