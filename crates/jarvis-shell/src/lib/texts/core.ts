// What the central core says in each of its states, and the full screen's
// panels. Part of `texts`.

export const coreTexts = {
  rest: { title: "Au repos", caption: "Dis « Jarvis » pour commencer" },
  paused: { title: "En pause", caption: "Dis « Jarvis » pour reprendre" },
  listening: { title: "Je t'écoute", caption: "Parle" },
  thinking: { title: "Je réfléchis", caption: null },
  speaking: { title: "Je parle", caption: "Dis « stop » pour m'arrêter" },
  waiting: { title: "J'attends ta réponse", caption: "Dis « oui » ou « non »" },
  waking: { title: "Je m'éveille", caption: null },
  /** The core's name for assistive technologies. */
  label: "État de Jarvis",
} as const;

/**
 * What changes while the microphone does not listen by itself: cut, or in
 * push to talk. The states it leaves out keep `coreTexts`' words.
 */
export const closedTexts = {
  muted: {
    rest: { title: "Micro coupé", caption: "Rétablis-le pour me parler" },
    paused: { title: "En pause", caption: "Rétablis le micro pour reprendre" },
    speaking: { title: "Je parle", caption: null },
    waiting: { title: "J'attends ta réponse", caption: "Micro coupé : réponds sur la carte" },
  },
  ptt: {
    rest: { title: "Au repos", caption: "Maintiens Espace pour parler" },
    paused: { title: "En pause", caption: "Maintiens Espace pour reprendre" },
    speaking: { title: "Je parle", caption: "Maintiens Espace pour m'interrompre" },
    waiting: { title: "J'attends ta réponse", caption: "Dis « oui » ou « non », Espace maintenu" },
  },
} as const;

/** The full screen's panels. */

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
    caption: (n: number) => (n === 1 ? "1 page" : `${n} pages`),
    more: (n: number) => (n === 1 ? "1 autre page" : `${n} autres pages`),
  },
} as const;

