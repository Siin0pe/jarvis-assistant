// The first launch: its autostart question, its models, the journey's frame
// and the steps' words. Part of `texts` (JAR-284).

import { onboardingTexts } from "./onboarding";
import { UNREACHABLE } from "./shared";

export const firstLaunch = {
  autostart: {
    title: "Lancer au démarrage",
    help: "Jarvis démarre avec l'ordinateur et attend dans la zone de notification, sans ouvrir de fenêtre.",
    /** The first launch's question. */
    question: "Lancer Jarvis au démarrage ?",
    questionHelp:
      "Il attendra dans la zone de notification, sans ouvrir de fenêtre. Tu pourras changer d'avis dans Réglages, Fonctions.",
    yes: "Oui, au démarrage",
    no: "Non merci",
    accepted: "Jarvis se lancera au démarrage de l'ordinateur.",
    declined: "Jarvis ne se lancera pas au démarrage.",
    /** A development build, or no core. */
    unavailable: "Cette version de Jarvis ne peut pas se lancer au démarrage.",
    loadFailed: "Le démarrage automatique n'a pas pu être lu.",
    changeFailed: "Le système a refusé le changement.",
    /** The system answers with the position it had. */
    kept: "Le système a gardé l'ancien réglage.",
    unreachable: "Jarvis ne répond pas : rien n'a changé.",
    retry: "Réessayer",
  },
  screens: {
    /** A screen whose content comes with a later ticket. */
    notYet: "Cet écran n'est pas encore disponible.",
  },
  onboarding: {
    /** The first launch's heading and lead (mockup 04, top board). */
    title: "Jarvis s'installe",
    lead: "Il télécharge une seule fois ce qu'il faut pour comprendre, réfléchir et parler sur cet ordinateur. Ensuite, il fonctionne sans connexion.",
    /** The progress bar's accessible name. */
    download: "Téléchargement des modèles",
    /** « 8,1 Go sur 13,4 Go »; each size already carries its unit. */
    size: (done: string, total: string) => `${done} sur ${total}`,
    /**
     * The core's time left, in words: « environ 3 minutes ». Rounded to the
     * minute past one, so a short wait reads as one; the core omits it until
     * its speed is measured.
     */
    remaining: (ms: number) => {
      if (ms < 60_000) {
        const seconds = Math.max(1, Math.round(ms / 1_000));
        return `environ ${seconds} seconde${seconds > 1 ? "s" : ""}`;
      }
      if (ms < 3_600_000) {
        const minutes = Math.max(1, Math.round(ms / 60_000));
        return `environ ${minutes} minute${minutes > 1 ? "s" : ""}`;
      }
      const hours = Math.floor(ms / 3_600_000);
      const minutes = Math.round((ms % 3_600_000) / 60_000);
      return minutes === 0 ? `environ ${hours} h` : `environ ${hours} h ${minutes}`;
    },
    /** Before the core has listed what is installed. */
    checking: "Lecture des modèles…",
    /** The whole run ended. */
    done: "Terminé",
    paused: "Téléchargement en pause",
    /** Stops the download at the byte reached (`models.pause`). */
    pause: "Mettre en pause",
    resume: "Reprendre",
    retry: "Réessayer",
    /**
     * The retry under the list, read by a screen reader: the visible word
     * stays « Réessayer ». The core resumes every model not installed.
     */
    retryAll: "Réessayer le téléchargement des modèles qui ont échoué",
    /** The state line when a run ended with a failed model. */
    stopped: "Le téléchargement s'est arrêté.",
    /** The first launch's way out, once every model is ready. */
    continue: "Continuer",
    light: "Installer plutôt le modèle léger",
    /** A command the core never received (the bridge is down). */
    unreachable: UNREACHABLE,
    /** The models folder could not be read (a `failed` installation). */
    installFailed: (reason: string) => `L'installation n'a pas pu être lue : ${reason}`,
    /** One model's download failed. */
    itemFailed: (reason: string) => `Échec du téléchargement : ${reason}`,
    /** A pause, a resume or a retry the core refused. */
    commandRefused: (code: string) => `Jarvis n'a pas pu changer le téléchargement (${code}).`,
    parts: {
      language: "Modèle de langage",
      vision: "Partie vision du modèle (même Qwen3 8)",
      listening: "Écoute et reconnaissance vocale",
      voice: "Voix",
      voiceFr: "Voix française",
      voiceEn: "Voix anglaise",
    },
  },
  /** The first-launch journey's frame and its steps (JAR-263, JAR-264, JAR-269). */
  journey: onboardingTexts,
} as const;
