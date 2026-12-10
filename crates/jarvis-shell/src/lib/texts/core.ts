// What the central core says in each of its states, and the full screen's
// panels. Part of `texts` (JAR-284).

export const coreTexts = {
  rest: { title: "Au repos", caption: "Dis « Jarvis » pour commencer" },
  paused: { title: "En pause", caption: "La conversation est gardée" },
  listening: { title: "Je t'écoute", caption: "Parle, je suis là" },
  thinking: { title: "Je réfléchis", caption: "La réponse arrive" },
  speaking: { title: "Je parle", caption: "Dis « stop » pour m'arrêter" },
  waiting: { title: "Jarvis attend ta réponse", caption: "Dis « oui » ou « non »" },
  /** The core's name for assistive technologies. */
  label: "État de Jarvis",
  /** Under the core when less motion is asked, by the system or the setting (ENF-07, JAR-180, JAR-246). */
  stillMotion: "Animations figées : moins de mouvement demandé",
} as const;

/** The full screen's panels (JAR-144). */

export const panelTexts = {
  activity: {
    title: "Activité",
    /** The steps no longer shown, above the list. */
    earlier: (n: number) => (n === 1 ? "1 étape plus tôt" : `${n} étapes plus tôt`),
    /** What a step's right column says, by its state; a step done shows its duration. */
    state: {
      planned: "à venir",
      waiting: "ton accord",
      running: "en cours",
      failed: "échec",
      refused: "refusé",
      stopped: "arrêté",
      skipped: "non lancé",
    },
    /** A step's progress, when its tool counts: « 12/40 ». */
    progress: (done: number, total: number) => `${done}/${total}`,
  },
  sources: {
    title: "Recherche web",
    caption: (n: number) => (n === 1 ? "1 page lue pour cette réponse" : `${n} pages lues pour cette réponse`),
    more: (n: number) => (n === 1 ? "1 autre page" : `${n} autres pages`),
  },
} as const;

