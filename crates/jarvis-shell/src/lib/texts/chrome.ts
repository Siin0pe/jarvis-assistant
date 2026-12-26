// The HUD's chrome: the badges and the model's state, the header's clock and
// telemetry, the bridge's words, the navigation, the keys, and the core's
// notices and orb. Part of `texts`.

import type { OrbState } from "../orb/state";
import type { NoticeLevel } from "../protocol/NoticeLevel";
import type { ShortcutAction } from "../protocol/ShortcutAction";
import type { VoiceMode } from "../protocol/VoiceMode";
import { PAUSE_LISTENING, UNREACHABLE } from "./shared";
import type { BadgeState } from "./vocabulary";

export const chrome = {
  badge: {
    active: "Actif",
    ready: "Prêt",
    waiting: "En attente",
    working: "En cours",
    error: "Erreur",
  } satisfies Record<BadgeState, string>,
  progress: {
    /** Read by a screen reader when the progress has no known end. */
    indeterminate: "En cours",
  },
  brand: {
    name: "Jarvis",
  },
  /** The line under the full screen's date. */
  upcoming: {
    /** Read before the time and the title by a screen reader. */
    label: "À venir :",
  },
  /** The model's state in the full screen's header. */
  modelState: {
    starting: "Le modèle démarre",
    downloading: "Téléchargement du modèle",
    stopped: "Modèle arrêté",
    degraded: "Le modèle répond mal",
    down: "Le modèle est en panne",
    /** Under « en panne »: what brings the model back. */
    downHint: "Choisis un autre modèle dans les réglages, ou relance Jarvis.",
  },
  telemetry: {
    /** The footer's telemetry, read by a screen reader as one group. */
    label: "Mesures",
    cpu: "CPU",
    gpu: "GPU",
    speed: "Débit",
    units: { gigabytes: "Go", tokensPerSecond: "jetons/s", percent: "%" },
  },
  bridge: {
    /** Shown when the core's event feed does not open; its reason goes to the log. */
    feedFailed: "Jarvis ne répond pas. Ferme-le, puis relance-le.",
  },
  nav: {
    /** The way back to the full screen, from every other screen. */
    back: "Revenir à Jarvis",
    settings: "Réglages",
    /** The gear while a downloaded update waits: it opens « Mises à jour ». */
    settingsUpdate: "Réglages · mise à jour prête",
    history: "Historique",
    /** The corner's way to the orb, as Escape does. */
    reduce: "Réduire en orbe",
    /** The full screen's corner button: only the orb and the words, and back. */
    minimalView: "Vue épurée",
    showAll: "Tout afficher",
    /** The full screen's help: the keys, behind a small corner button. */
    help: "Aide",
    /** The reduced window's button, read by a screen reader. */
    openFullscreen: "Ouvrir le plein écran",
    /** Shown when the window could not be switched. */
    switchFailed: "La fenêtre n'a pas pu changer.",
  },
  keys: {
    /** The full screen's help panel, above its keys. */
    title: "Raccourcis",
    /** Held in the window to speak. */
    ptt: { keys: ["Espace"], action: "Parler, touche maintenue" },
    /** Typing a letter opens the field (window key, always there). */
    type: { keys: ["A…Z"], action: "Écrire une demande" },
    /** Escape reduces the window to the orb (the tray's « Passer en mode orbe »). */
    reduce: { keys: ["Échap"], action: "Passer en mode orbe" },
    /** Ctrl+E (Cmd+E on macOS), in the window. */
    minimalView: "Passer à la vue épurée",
    /** What each global shortcut does, beside its keys. */
    actions: {
      wake: "M'appeler",
      pause: "Me mettre en pause",
      stop: "M'arrêter",
    } satisfies Record<ShortcutAction, string>,
    /** The Super key (Tauri's `Super`, `Meta`, `Command`), as each system names it. */
    superKey: { windows: "Win", macos: "Cmd", linux: "Super" },
    /** Key names as the user's keyboard shows them. */
    names: {
      Control: "Ctrl",
      Shift: "Maj",
      Space: "Espace",
    } as Record<string, string>,
  },
  /** The core's notices, by the orb and on the full screen. */
  notices: {
    /** The live region's name, read by a screen reader. */
    region: "Messages de Jarvis",
    /** The word of a level that asks for attention, so it is not told by its color alone. */
    level: {
      warning: "Attention",
      error: "Erreur",
    } satisfies Partial<Record<NoticeLevel, string>>,
    /** The close button, read with the notice's text. */
    dismiss: "Fermer",
    /** Shown on a notice whose command the core refused. */
    refused: "Jarvis n'a pas pu le faire. Réessaie dans un instant.",
    /** Shown on a notice whose command never reached the core. */
    unreachable: UNREACHABLE,
    /** The folded oldest notice's button, to read it whole. */
    unfold: "Déplier",
    /** Notices past the ones shown: « 2 autres messages ». */
    more: (count: number) => (count === 1 ? "1 autre message" : `${count} autres messages`),
  },
  orb: {
    /** What the orb shows, read aloud by a screen reader (the mockup's captions). */
    states: {
      rest: "Au repos, attend « Jarvis »",
      paused: "En pause, garde la conversation",
      listening: "T'écoute",
      thinking: "Réfléchit",
      speaking: "Parle",
      waiting: "Attend ta réponse",
      waking: "S'éveille",
    } satisfies Record<OrbState, string>,
    /** At rest, while the microphone does not listen by itself. */
    closed: {
      muted: "Au repos, micro coupé",
      ptt: "Au repos, appuyer pour parler",
    } satisfies Record<Exclude<VoiceMode, "listen">, string>,
    /** What each state looks like, under the six orbs of the mockup's frame. */
    captions: {
      rest: "Au repos, attend « Jarvis »",
      paused: "En pause, garde la conversation",
      listening: "T'écoute, le spectre suit ta voix",
      thinking: "Réfléchit, l'anneau accélère",
      speaking: "Parle, le cœur bat",
      waiting: "Attend ta réponse, passe à l'ambre",
      waking: "S'éveille, une lumière fait le tour",
    } satisfies Record<OrbState, string>,
    /** The mockup frame's title. */
    statesTitle: "Le noyau réduit, selon ce que fait Jarvis",
    /** Said by a screen reader at each wake (`listen.woke`). */
    woke: "Jarvis t'a entendu",
    /** The orb's right-click menu, the tray icon's actions too. */
    menu: {
      /** The menu's name, read by a screen reader. */
      label: "Menu de Jarvis",
      open: "Ouvrir en plein écran",
      /** The listening item, as the tray icon's: pause, resume, or start. */
      pause: PAUSE_LISTENING,
      resume: "Reprendre l'écoute",
      listen: "Écouter",
      stop: "Arrêter la voix",
      settings: "Réglages",
      quit: "Quitter Jarvis",
      /** The core refused an item. */
      refused: "Jarvis n'a pas pu le faire. Réessaie dans un instant.",
      /** « Écouter » while the microphone is cut, or in push to talk. */
      closed: "Mon micro n'écoute pas : change-le en plein écran.",
      /** The item never reached the core. */
      unsent: "Jarvis ne répond pas : rien n'a changé.",
    },
  },
} as const;
