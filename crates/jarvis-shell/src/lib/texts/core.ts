// What the central core says in each of its states, and the full screen's
// panels. Part of `texts`.

import { msg } from "../language.svelte";
export const coreTexts = {
  rest: {
    get title() { return msg("core-rest-title"); },
    get caption() { return msg("core-rest-caption"); }
  },
  paused: {
    get title() { return msg("core-paused-title"); },
    get caption() { return msg("core-paused-caption"); }
  },
  listening: {
    get title() { return msg("core-listening-title"); },
    get caption() { return msg("core-listening-caption"); }
  },
  thinking: {
    get title() { return msg("core-thinking-title"); },
    caption: null,
    /** While the steps show beside the core. */
    get activity() { return msg("core-thinking-activity"); }
  },
  speaking: {
    get title() { return msg("core-speaking-title"); },
    get caption() { return msg("core-speaking-caption"); }
  },
  waiting: {
    get title() { return msg("core-waiting-title"); },
    get caption() { return msg("core-waiting-caption"); },
    /** A card that takes no spoken « oui ». */
    get noOnly() { return msg("core-waiting-no-only"); },
    /** No spoken answer is heard. */
    get onCard() { return msg("core-waiting-on-card"); }
  },
  waking: {
    get title() { return msg("core-waking-title"); },
    get caption() { return msg("core-waking-caption"); },
    downloading: (percent: number) => msg("core-waking-downloading", { percent: String(percent) }),
    get downloadingUnknown() { return msg("core-waking-downloading-unknown"); }
  },
  down: {
    get title() { return msg("core-down-title"); },
    get caption() { return msg("core-down-caption"); }
  },
  /** The core's name for assistive technologies. */
  get label() { return msg("core-label"); },
} as const;

/**
 * What changes while the microphone does not listen by itself: cut, or in
 * push to talk. The states it leaves out keep `coreTexts`' words.
 */
export const closedTexts = {
  muted: {
    rest: {
      get title() { return msg("core-muted-rest-title"); },
      get caption() { return msg("core-muted-rest-caption"); }
    },
    paused: {
      get title() { return msg("core-muted-paused-title"); },
      get caption() { return msg("core-muted-paused-caption"); }
    },
  },
  ptt: {
    rest: {
      get title() { return msg("core-ptt-rest-title"); },
      get caption() { return msg("core-ptt-rest-caption"); }
    },
    paused: {
      get title() { return msg("core-ptt-paused-title"); },
      get caption() { return msg("core-ptt-paused-caption"); }
    },
    speaking: {
      get title() { return msg("core-ptt-speaking-title"); },
      get caption() { return msg("core-ptt-speaking-caption"); }
    },
    waiting: {
      get title() { return msg("core-ptt-waiting-title"); },
      get caption() { return msg("core-ptt-waiting-caption"); },
      get noOnly() { return msg("core-ptt-waiting-no-only"); }
    },
  },
} as const;

/** What the core says at rest when Jarvis cannot hear the user at all. */
export const deafTexts = {
  noDevice: {
    get title() { return msg("core-no-device-title"); },
    get caption() { return msg("core-no-device-caption"); }
  },
  failed: {
    get title() { return msg("core-voice-failed-title"); },
    get caption() { return msg("core-voice-failed-caption"); }
  },
} as const;

/** The full screen's panels. */

export const panelTexts = {
  activity: {
    get title() { return msg("core-activity-title"); },
    /** The steps no longer shown, above the list. */
    earlier: (n: number) => msg("core-activity-earlier", { count: n }),
    later: (n: number) => msg("core-activity-later", { count: n }),
    /** What a step's right column says, by its state; a step done shows its duration. */
    state: {
      get planned() { return msg("core-activity-state-planned"); },
      get waiting() { return msg("core-activity-state-waiting"); },
      get running() { return msg("core-activity-state-running"); },
      get failed() { return msg("core-activity-state-failed"); },
      get refused() { return msg("core-activity-state-refused"); },
      get stopped() { return msg("core-activity-state-stopped"); },
      get skipped() { return msg("core-activity-state-skipped"); },
    },
    /** A step's progress, when its tool counts: « 12/40 ». */
    progress: (done: number, total: number) => msg("core-activity-progress", { done: String(done), total: String(total) }),
  },
  sources: {
    get title() { return msg("core-sources-title"); },
    more: (n: number) => msg("core-sources-more", { count: n }),
  },
} as const;

