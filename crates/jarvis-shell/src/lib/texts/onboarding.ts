// The first-launch journey's texts (JAR-263, JAR-264; ADR-0072): the seven
// steps' names, one plain sentence each, the welcome step's two sober
// sentences and what stays on this computer, the machine step's facts and
// advice, and the frame's way through. The core sends the list and the
// current step; these are the words it is shown with.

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
} as const;
