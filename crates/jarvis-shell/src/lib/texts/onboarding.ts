// The first-launch journey's texts (ADR-0072, ADR-0129): the
// eight steps' names, a short lead where one is needed, the folder step's
// words, the welcome step's line, the machine step's facts and advice, the
// ready step's shortcuts and example, and the frame's way through. The core
// sends the list and the current step; these are the words it is shown with.

import type { Lang } from "../protocol/Lang";
import type { ModelsFolderProblem } from "../protocol/ModelsFolderProblem";
import type { ModelStrength } from "../protocol/ModelStrength";
import type { OnboardingStep } from "../protocol/OnboardingStep";
import { UNREACHABLE } from "./shared";

/** Optional variant label when a retired tier shares the model name of a tier on offer (ADR-0123). */
const MODEL_VARIANTS = {
  toolUse: null,
  balanced: null,
  precision: "Haute précision",
  largeDense: null,
  mostCapable: null,
  fastLarge: "16 Go",
  denseCapable: null,
} satisfies Record<ModelStrength, string | null>;

export const onboardingTexts = {
  /** The rail's accessible name. */
  rail: "Étapes de l'accueil",
  steps: {
    folder: "Le dossier",
    welcome: "Bienvenue",
    machine: "La machine",
    model: "Le modèle",
    voice: "Langue et voix",
    microphone: "Le micro",
    download: "Le téléchargement",
    ready: "Prêt",
  } satisfies Record<OnboardingStep, string>,
  /**
   * What the user does on each step, in the second person, as the rest of
   * the HUD; `null` where the step's title and content are enough.
   */
  leads: {
    folder: "Choisis où Jarvis range ses modèles d'IA.",
    welcome: null,
    machine: null,
    model: "Choisis le modèle de langage.",
    voice: "Choisis la langue et la voix de Jarvis.",
    microphone: "Choisis ton micro.",
    download: "Tu peux fermer Jarvis : le téléchargement reprendra.",
    ready: "Dis « Jarvis » pour lui parler, ou écris-lui.",
  } satisfies Record<OnboardingStep, string | null>,
  /**
   * The first step: where the heavy models go, the folder's disk, its free
   * space and the space the proposed model needs (ADR-0129).
   */
  folderStep: {
    reading: "Lecture du dossier…",
    disk: "Disque",
    folder: "Dossier",
    free: "Place libre",
    needed: "Place nécessaire",
    nothing: "Aucune : les modèles sont déjà là",
    unknown: "Inconnue",
    change: "Changer de dossier",
    pickTitle: "Choisis un dossier pour les modèles",
    note: "Un autre dossier redémarre Jarvis.",
    locked: "Le dossier se choisit au premier lancement.",
    /** The card's own model does not fit the disk; a lighter one does. */
    lighter: "Pas assez de place pour le modèle conseillé. Change de dossier, ou continue avec un modèle plus léger.",
    noRoom: "Pas assez de place pour les modèles : libère de la place ou change de dossier.",
    refused: {
      invalid: "Jarvis n'accepte pas ce dossier : choisis-en un autre.",
      own_folder: "Ce dossier est réservé à Jarvis : choisis-en un autre.",
      not_writable: "Jarvis ne peut pas écrire dans ce dossier.",
      disk_full: "Il n'y a pas assez de place sur ce disque.",
      unavailable: "Jarvis n'a pas pu enregistrer le dossier.",
    } satisfies Record<ModelsFolderProblem, string>,
  },
  /** The welcome step: what Jarvis does, in one line. */
  welcome: {
    what: "Jarvis répond à ta voix et agit pour toi.",
  },
  /** The machine step, drawn from `OnboardingState.machine`, never guessed. */
  machine: {
    reading: "Lecture de ta machine…",
    parts: {
      card: "Carte graphique",
      processor: "Processeur",
      memory: "Mémoire vive",
    },
    units: {
      videoMemory: "Go de mémoire vidéo",
      memory: "Go",
      cores: (count: number) => (count === 1 ? "cœur" : "cœurs"),
      threads: (count: number) => (count === 1 ? "fil" : "fils"),
    },
    driver: (version: string) => `Pilote ${version}`,
    advice: {
      noCard: "Aucune carte graphique compatible trouvée : les réponses seront plus lentes.",
      memoryUnread: "Jarvis n'a pas pu lire la mémoire vidéo : choisis ton modèle toi-même.",
      belowSmallest: "Ta carte est un peu juste : les réponses seront plus lentes.",
      driverTooOld: (minimum: number) =>
        `Mets à jour ton pilote NVIDIA (version ${minimum} ou plus), puis relance Jarvis.`,
    },
  },
  /** What a screen reader hears when the step changes. */
  announce: (position: number, total: number, title: string) => `Étape ${position} sur ${total} : ${title}`,
  previous: "Précédent",
  next: "Suivant",
  /**
   * The microphone step may be passed (ADR-0072 point 2): its primary
   * button says so until Jarvis heard its name.
   */
  pass: "Passer",
  /** The last step ends the journey (`onboarding.finish`). */
  finish: "Terminer",
  /**
   * A move the core refused. Its reason is the core's English; the HUD says
   * what the user can act on, and names the step asked for.
   */
  refused: (step: string) => `Impossible d'aller à « ${step} » pour le moment.`,
  /** A command the core never received (the bridge is down). */
  unreachable: UNREACHABLE,
  /** The preselected profile could not be written when the model step was left. */
  profileRefused: "Jarvis n'a pas pu enregistrer le modèle présélectionné.",
  /**
   * « Le modèle »: the model the card proposes first, the rest of the
   * catalogue folded, and the user's own GGUF file. The core decides what fits;
   * the step only shows it and reports the choice.
   */
  modelStep: {
    /** The list's accessible name. */
    list: "Modèles de langage",
    /** The download size, on a row. */
    download: (size: string) => `Téléchargement ${size}`,
    /** The minimum video memory, and the RAM offload note above 8 GB. */
    memory: (gib: number) =>
      gib > 8 ? `${gib} Go VRAM (ou dès 8 Go + RAM)` : `Dès ${gib} Go VRAM`,
    /** A row's facts: the minimum memory and its download. */
    detail: (memory: string, size: string) => `${memory} · Téléchargement ${size}`,
    /** The recommended model's mark. */
    proposed: "Recommandé pour ton PC",
    /** The fold that holds every model but the recommended one. */
    others: "Autres modèles",
    /**
     * Why a model larger than the card cannot be chosen: the card it asks
     * for, and the user's card's memory when the core read it (« 8 Go »).
     */
    tooBig: (gib: number, has: string | null) =>
      has === null
        ? `Demande une carte de ${gib} Go.`
        : `Demande une carte de ${gib} Go, la tienne en a ${has}.`,
    /** Why a model the disk has no room for cannot be chosen. */
    noRoom: "Pas assez de place sur le disque.",
    /** Leaving the step with a model the disk has no room for. */
    chosenNoRoom: "Pas assez de place pour ce modèle : libère de la place ou choisis-en un plus léger.",
    /** Each model's displayed title: its name from the catalogue, plus its variant when shared. */
    title: (name: string, strength: ModelStrength) => {
      const variant = MODEL_VARIANTS[strength];
      return variant === null ? name : `${name} · ${variant}`;
    },
    /** What each model brings, in one line. */
    strengths: {
      toolUse: "Rapide, même sur une petite carte.",
      balanced: "Bon équilibre vitesse et qualité au quotidien.",
      precision: "Même modèle en Q8, réponses plus fines.",
      largeDense: "Modèle dense 27 B, téléchargement plus léger.",
      mostCapable: "MoE complet (3 B actifs), fluide même avec déchargement en RAM.",
      fastLarge: "MoE rapide (3 B actifs), compressé pour 16 Go ; téléchargement plus lourd.",
      denseCapable: "Modèle dense 30 B, téléchargement plus léger que Qwen4.",
    } satisfies Record<ModelStrength, string>,
    /** A GGUF file of the user's own. */
    bring: "Utiliser ton propre modèle",
    /**
     * What the button accepts, under it: one GGUF file of a conversation
     * model, and the largest the card holds when the core knows it.
     */
    bringHint: (max: string | null) =>
      max === null
        ? "Un modèle de conversation, en un seul fichier .gguf."
        : `Un modèle de conversation, en un seul fichier .gguf de ${max} au plus.`,
    /** The file picker's title. */
    pickTitle: "Choisis un fichier de modèle (.gguf)",
    /** The file picker's filter. */
    pickFilter: "Fichier de modèle (.gguf)",
    /** The brought model's name before the user picks a file. */
    custom: "Ton modèle",
    /** The core refused the file: one part of a model in several files. */
    splitGguf: (file: string) =>
      `${file} n'est qu'une partie d'un modèle : choisis un modèle en un seul fichier.`,
    /** The core refused the file: larger than the card holds. */
    tooLarge: (file: string, size: string, max: string) =>
      `${file} fait ${size} : ta carte en prend ${max} au plus.`,
    /** The core refused the file: its header is not a GGUF one. */
    notGguf: (file: string) => `${file} n'est pas un fichier de modèle : choisis-en un autre.`,
    /** The file cannot be read, or its path is not one Jarvis accepts. */
    unreadable: "Jarvis n'a pas pu lire ce fichier : choisis-en un autre.",
    /** `profile.list` could not be read (its reason is in the log). */
    failed: "Jarvis n'a pas pu lire les modèles.",
    retry: "Réessayer",
    /** `profile.add` while the core checks the file. */
    checking: "Vérification du fichier…",
    /** A `profile.select` the core refused (a switch is already running). */
    refused: "Jarvis n'a pas pu choisir ce modèle pour le moment.",
  },
  /**
   * The « Langue et voix » step: the language of the voice and of
   * the answers, the voice of that language among `models.lock`'s, and the
   * test listen.
   */
  voiceStep: {
    /** The two groups' names. */
    language: "Langue",
    voice: "Voix",
    /** The languages of the journey, in their own names. */
    languages: { fr: "Français", en: "Anglais" } satisfies Record<Lang, string>,
    /** The voice in use while its model downloads, on its row. */
    downloading: "En téléchargement",
    /** The test listen's button. */
    test: "Écouter un essai",
    /**
     * The chosen voice is not downloaded: under the test button, and in its
     * place when the HUD has no sample of that voice.
     */
    notDownloaded: (name: string) =>
      `La voix ${name} n'est pas encore téléchargée.`,
    /** `voice.list` has no voice for this language: nothing to test. */
    noVoice: "Aucune voix pour cette langue.",
    /** `voice.list` while it is read. */
    loading: "Lecture des voix…",
    /** `voice.list` could not be read (its reason is in the log). */
    failed: "Jarvis n'a pas pu lire les voix.",
    retry: "Réessayer",
  },
  /** The discreet line the frame carries during the steps after the choice. */
  download: {
    /** The bar's visible and accessible name. */
    name: "Téléchargement des modèles",
    /** The share done: « 61 % ». */
    percent: (share: number) => `${share} %`,
    /** In place of the time left, when the download stands still. */
    paused: "En pause",
    failed: "Interrompu",
    /** Under the bar, on the microphone step, while Jarvis cannot hear his name yet. */
    wakeLater: "Tu pourras dire « Jarvis » à la fin du téléchargement.",
  },
  /** The microphone and wake-word step. */
  microphone: {
    /** The microphone list's label. */
    choose: "Ton micro",
    /** The level meter's visible and accessible name. */
    level: "Niveau du micro",
    /** The step waits for one « Jarvis ». */
    waiting: "Dis « Jarvis ».",
    /** The wake word was heard. */
    heard: "Jarvis t'a entendu.",
    /** Nothing was heard within the step's wait (`WAKE_WAIT_MS`). */
    timeout: "Rien entendu. Vérifie le micro choisi, puis réessaie.",
    retry: "Réessayer",
    /** `audio.devices` listed nothing. */
    noMicrophone: "Aucun micro trouvé. Branche un micro, puis réessaie.",
    /** `audio.devices` was refused or did not answer. */
    devicesFailed: "Jarvis n'a pas pu lire les micros.",
    /** The settings, where the chosen microphone is kept, could not be read. */
    settingsFailed: "Jarvis n'a pas pu lire le micro choisi.",
    loading: "Lecture du micro…",
  },
  /** The last step: the user's own shortcuts, an example, the end. */
  ready: {
    /** Above the shortcuts, each with the keys the core reports. */
    shortcuts: "Tes raccourcis",
    /** While the first snapshot's shortcuts have not arrived. */
    loading: "Lecture de tes raccourcis…",
    /** The core knows no working shortcut: the voice and typing remain. */
    none: "Aucun raccourci global n'est actif.",
    /** Above the sentence to try, said by the user. */
    exampleLabel: "Essaie, par exemple",
    /** The sentence the user says or types. */
    example: "Jarvis, quelle heure est-il ?",
    /**
     * The microphone step was passed without one « Jarvis » (ADR-0072
     * point 2): the step says so instead of hiding it.
     */
    notTested: "Jarvis ne t'a pas encore entendu dire son nom.",
  },
} as const;
