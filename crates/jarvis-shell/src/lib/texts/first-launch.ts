// The first launch: its autostart question, its models, the journey's frame
// and the steps' words. Part of `texts`.

import type { ModelFailure } from "../protocol/ModelFailure";
import { onboardingTexts } from "./onboarding";
import { UNREACHABLE } from "./shared";

export const firstLaunch = {
  autostart: {
    title: "Lancer au démarrage",
    /** What opens, by system: Windows puts a new icon under the clock's arrow, and Wayland places the orb itself. */
    help: {
      windows: "Jarvis s'ouvre en orbe, en bas à droite de l'écran. Son icône est près de l'horloge, parfois sous la flèche ^.",
      macos: "Jarvis s'ouvre en orbe, en bas à droite de l'écran. Son icône est dans la barre des menus.",
      linux: "Jarvis s'ouvre en orbe. Son icône est dans la zone de notification.",
    },
    /** The first launch's question. */
    question: "Lancer Jarvis au démarrage ?",
    yes: "Oui, au démarrage",
    no: "Non merci",
    accepted: "Jarvis se lancera au démarrage de l'ordinateur.",
    declined: "Jarvis ne se lancera pas au démarrage.",
    /** A development build, or no core. */
    unavailable: "Cette version de Jarvis ne peut pas se lancer au démarrage.",
    loadFailed: "Jarvis n'a pas pu lire le démarrage automatique.",
    changeFailed: "Le système a refusé le changement.",
    /** The system answers with the position it had. */
    kept: "Le système a gardé l'ancien réglage.",
    unreachable: "Jarvis ne répond pas : rien n'a changé.",
    retry: "Réessayer",
  },
  onboarding: {
    /** The first launch's heading (mockup 04, top board). */
    title: "Jarvis s'installe",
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
    retryAll: "Réessayer les modèles en échec",
    /** The state line when a run ended with a failed model. */
    stopped: "Le téléchargement s'est arrêté.",
    /** The first launch's way out, once every model is ready. */
    continue: "Continuer",
    light: "Installer plutôt le modèle léger",
    /** A command the core never received (the bridge is down). */
    unreachable: UNREACHABLE,
    /** Why a model, or the whole installation, failed: what to do about it. */
    failures: {
      server: "Le serveur ne répond pas : vérifie ta connexion.",
      damaged: "Le fichier reçu est abîmé. Réessaie.",
      disk_full: "Le disque est plein : libère de la place.",
      busy: "Un autre téléchargement des modèles est déjà en cours.",
      folder: "Jarvis ne peut pas écrire dans le dossier des modèles.",
      other: "Le téléchargement a échoué. Réessaie.",
    } satisfies Record<ModelFailure, string>,
    /** A pause, a resume or a retry the core refused. */
    commandRefused: "Le téléchargement n'a pas changé. Réessaie dans un instant.",
    parts: {
      language: "Modèle de langage",
      vision: "Vision (pour regarder l'écran)",
      listening: "Écoute",
      voice: "Voix",
      voiceFr: "Voix française",
      voiceEn: "Voix anglaise",
    },
  },
  /** The first-launch journey's frame and its steps. */
  journey: onboardingTexts,
} as const;
