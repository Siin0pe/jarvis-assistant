// The first-launch journey's texts (JAR-263, JAR-264, JAR-269; ADR-0072): the
// seven steps' names, one plain sentence each, the welcome step's two sober
// sentences and what stays on this computer, the machine step's facts and
// advice, the ready step's shortcuts and example, and the frame's way
// through. The core sends the list and the current step; these are the words
// it is shown with.

import type { Lang } from "../protocol/Lang";
import type { ModelStrength } from "../protocol/ModelStrength";
import type { OnboardingStep } from "../protocol/OnboardingStep";
import { privacyTexts } from "./privacy";
import { UNREACHABLE } from "./shared";

export const onboardingTexts = {
  /** The rail's accessible name. */
  rail: "Étapes de l'accueil",
  steps: {
    welcome: "Bienvenue",
    machine: "La machine",
    model: "Le modèle",
    voice: "Langue et voix",
    microphone: "Le micro",
    download: "Le téléchargement",
    ready: "Prêt",
  } satisfies Record<OnboardingStep, string>,
  /** What each step settles, in the second person, as the rest of the HUD. */
  leads: {
    welcome: "Nous allons préparer Jarvis ensemble, en quelques étapes. Rien n'est choisi à ta place.",
    machine: "Jarvis regarde la carte graphique de ton ordinateur et sa mémoire vidéo, pour proposer un modèle qui tourne bien.",
    model: "Choisis le modèle de langage qui répondra, selon ce que ta machine peut faire.",
    voice: "Choisis la langue de Jarvis et écoute sa voix avant de continuer.",
    microphone: "Choisis ton micro et dis « Jarvis » une fois. Tu peux passer cette étape.",
    download: "Jarvis installe le modèle choisi. Tu peux fermer Jarvis : il reprendra où il s'est arrêté.",
    ready: "Tout est en place. Dis « Jarvis » pour lui parler, ou écris-lui.",
  } satisfies Record<OnboardingStep, string>,
  /**
   * The welcome step (JAR-264): what Jarvis does, and what stays on this
   * computer. The second sentence is the privacy page's own lead, so the
   * list of online rights is written once: the update is checked at each
   * start and every 6 hours by default, without the user opening anything.
   */
  welcome: {
    what: "Jarvis écoute ta voix, comprend ta demande et répond, à l'écrit comme à l'oral, avec un modèle qui tourne sur cet ordinateur. Il peut aussi agir sur ton ordinateur, avec ton accord.",
    privacy: `Tout ce que tu dis, tes conversations et ce que Jarvis retient restent ici. ${privacyTexts.outLead}`,
  },
  /** The machine step, drawn from `OnboardingState.machine`, never guessed (JAR-264). */
  machine: {
    reading: "Lecture de ta machine…",
    /** A value the driver did not give: shown, never replaced by a zero. */
    unknown: "Non communiqué",
    facts: {
      card: "Carte graphique",
      memory: "Mémoire vidéo",
      driver: "Pilote",
    },
    advice: {
      noCard:
        "Aucune carte NVIDIA détectée : Jarvis tournera sur le processeur, plus lentement. Pour en profiter pleinement, installe une carte NVIDIA, puis relance Jarvis.",
      belowSmallest:
        "La mémoire vidéo de ta carte est sous le plus petit modèle : il tournera en partie sur le processeur, plus lentement. Tu peux continuer ainsi, ou utiliser une carte avec plus de mémoire.",
      driverTooOld: (minimum: number) =>
        `Ton pilote NVIDIA est trop ancien : la version ${minimum} ou plus récente est nécessaire. Mets-le à jour, puis relance Jarvis.`,
    },
  },
  /** What a screen reader hears when the step changes. */
  announce: (position: number, total: number, title: string) => `Étape ${position} sur ${total} : ${title}`,
  previous: "Précédent",
  next: "Suivant",
  /**
   * The microphone step may be passed (ADR-0072 point 2): its primary
   * button says so until Jarvis heard its name (JAR-267).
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
   * « Le modèle » (JAR-265): the catalogue as a list, the model the card
   * proposes, and the user's own GGUF file. The core decides what fits;
   * the step only shows it and reports the choice.
   */
  modelStep: {
    /** The list's accessible name. */
    list: "Modèles de langage",
    /** The download size, on a row. */
    download: (size: string) => `Téléchargement ${size}`,
    /** The video memory the model uses, on a row. */
    vram: (size: string) => `${size} de mémoire vidéo`,
    /** The proposed model's sober mark. */
    proposed: "Proposé pour ta carte",
    /** Why a model larger than the card cannot be chosen. */
    tooBig: (gib: number) => `Il demande une carte de ${gib} Go.`,
    /** What each model does best, in the research note's words. */
    strengths: {
      toolUse: "Le meilleur des petits modèles pour les outils.",
      balanced: "Un bon équilibre entre rapidité et qualité, avec la vision.",
      precision: "Le même modèle en précision supérieure, avec la vision.",
      largeDense: "Le plus grand modèle dense qui tient sur une carte de 16 Go.",
      mostCapable: "Le plus capable de la liste, avec la vision.",
    } satisfies Record<ModelStrength, string>,
    /** « Apporter mon modèle » : a GGUF file of the user's own. */
    bring: "Apporter mon modèle",
    /** The file picker's title. */
    pickTitle: "Choisis un modèle GGUF",
    /** The file picker's filter. */
    pickFilter: "Modèle GGUF",
    /** The brought model's name before the user picks a file. */
    custom: "Ton modèle",
    /** A brought model sits on the disk, nothing to download. */
    customOnDisk: "Sur ton disque, rien à télécharger.",
    /** The core refused the file: its header is not a GGUF one. */
    notGguf: (file: string) => `${file} n'est pas un fichier GGUF : choisis-en un autre.`,
    /** The file cannot be read, or its path is not one Jarvis accepts. */
    unreadable: "Jarvis n'a pas pu lire ce fichier : choisis-en un autre.",
    /** `profile.list` could not be read (its reason is in the log). */
    failed: "Les modèles n'ont pas pu être lus.",
    retry: "Réessayer",
    /** `profile.add` while the core checks the file. */
    checking: "Vérification du fichier…",
    /** A `profile.select` the core refused (a switch is already running). */
    refused: "Jarvis n'a pas pu choisir ce modèle pour le moment.",
  },
  /**
   * The « Langue et voix » step (JAR-266): the language of the voice and of
   * the answers, the voice of that language among `models.lock`'s, and the
   * test listen.
   */
  voiceStep: {
    /** The two groups' names. */
    language: "Langue",
    voice: "Voix",
    /** The languages of the journey, in their own names. */
    languages: { fr: "Français", en: "Anglais" } satisfies Record<Lang, string>,
    /** A voice whose model is not downloaded, on its row. */
    toDownload: "À télécharger",
    /** A voice the settings name but the core no longer lists, on its row. */
    absent: "Absente",
    /** The test listen's button. */
    test: "Écouter un essai",
    /** What the test listen says once the core took it. */
    testing: "Jarvis dit une phrase avec cette voix.",
    /**
     * The chosen voice is not downloaded: the button says it and sends
     * nothing, so the core is never asked for a voice it cannot speak.
     */
    notDownloaded: (name: string) =>
      `La voix ${name} n'est pas encore téléchargée : l'écoute d'essai arrivera après son téléchargement.`,
    /** The settings name a voice the core no longer lists. */
    absentVoice: (name: string) =>
      `La voix ${name} n'est plus disponible : choisis-en une autre.`,
    /** `voice.list` has no voice for this language: nothing to test. */
    noVoice: "Aucune voix pour cette langue : l'écoute d'essai n'est pas possible.",
    /** `voice.list` while it is read. */
    loading: "Lecture des voix…",
    /** `voice.list` could not be read (its reason is in the log). */
    failed: "Les voix n'ont pas pu être lues.",
    retry: "Réessayer",
  },
  /** The discreet line the frame carries during the steps after the choice. */
  download: {
    /** The progress bar's accessible name. */
    label: "Téléchargement du modèle de langage",
    /** The line's visible name. */
    name: "Modèle de langage",
    /** The figure's words, by the state of the download. */
    ready: "Prêt",
    paused: "En pause",
    failed: "Interrompu",
    waiting: "En attente",
    running: "En cours",
    /** « 7,4 Go sur 11,6 Go »; each size already carries its unit. */
    size: (done: string, total: string) => `${done} sur ${total}`,
  },
  /** The microphone and wake-word step (JAR-267). */
  microphone: {
    /** The microphone list's label. */
    choose: "Ton micro",
    /** The level meter's visible and accessible name. */
    level: "Niveau du micro",
    /** The step waits for one « Jarvis ». */
    waiting: "Dis « Jarvis » une fois, pour vérifier que le réveil marche.",
    /** The wake word was heard. */
    heard: "Jarvis t'a entendu.",
    /** Nothing was heard within the step's wait (JAR-267's 8 s). */
    timeout:
      "Toujours rien entendu. Vérifie que le micro choisi est le bon, puis réessaie. Tu peux aussi passer cette étape.",
    retry: "Réessayer",
    /** `audio.devices` listed nothing. */
    noMicrophone: "Aucun micro trouvé. Branche un micro, puis réessaie.",
    /** `audio.devices` was refused or did not answer. */
    devicesFailed: "Les micros n'ont pas pu être lus.",
    /** The settings, where the chosen microphone is kept, could not be read. */
    settingsFailed: "Le micro choisi n'a pas pu être lu.",
    loading: "Lecture du micro…",
  },
  /** The last step: the user's own shortcuts, an example, the end (JAR-269). */
  ready: {
    /** Above the shortcuts, each with the keys the core reports. */
    shortcuts: "Tes raccourcis",
    /** While the first snapshot's shortcuts have not arrived. */
    loading: "Lecture de tes raccourcis…",
    /** The core knows no working shortcut: the voice and typing remain. */
    none: "Aucun raccourci global n'est actif. Tu peux appeler Jarvis en lui parlant ou en lui écrivant.",
    /** Above the sentence to try, said by the user. */
    exampleLabel: "Essaie, par exemple",
    /** The sentence the user says or types. */
    example: "Jarvis, quelle heure est-il ?",
    /**
     * The microphone step was passed without one « Jarvis » (ADR-0072
     * point 2): the step says so instead of hiding it.
     */
    notTested: "Le mot-clé n'a pas été essayé. Tu peux appeler Jarvis par un raccourci ou en lui écrivant.",
  },
} as const;
