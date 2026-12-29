// The HUD's chrome: the badges and the model's state, the header's clock and
// telemetry, the bridge's words, the navigation, the keys, and the core's
// notices and orb. Part of `texts`.

import { msg } from "../language.svelte";
import type { OrbState } from "../orb/state";
import type { Lang } from "../protocol/Lang";
import type { Sky } from "../protocol/Sky";
import type { NoticeLevel } from "../protocol/NoticeLevel";
import type { ShortcutAction } from "../protocol/ShortcutAction";
import type { VoiceMode } from "../protocol/VoiceMode";
import type { BadgeState } from "./vocabulary";

export const chrome = {
  badge: {
    get active() { return msg("chrome-badge-active"); },
    get ready() { return msg("chrome-badge-ready"); },
    get waiting() { return msg("chrome-badge-waiting"); },
    get working() { return msg("chrome-badge-working"); },
    get error() { return msg("chrome-badge-error"); },
  } satisfies Record<BadgeState, string>,
  progress: {
    /** Read by a screen reader when the progress has no known end. */
    get indeterminate() { return msg("chrome-progress-indeterminate"); },
  },
  /** Words someone said or a name, in the language's quotation marks. */
  quoted: (text: string) => msg("chrome-quoted", { text }),
  /** The languages Jarvis offers, by their name in the current one. */
  languages: {
    name: (language: Lang) => msg(`chrome-languages-${language}`),
  },
  brand: {
    get name() { return msg("chrome-brand-name"); },
  },
  /** The line under the full screen's date. */
  upcoming: {
    /** Read before the time and the title by a screen reader. */
    get label() { return msg("chrome-upcoming-label"); },
  },
  /** The weather under the full screen's date. */
  weather: {
    /** Read before the temperature by a screen reader. */
    get label() { return msg("chrome-weather-label"); },
    /** Read before the time of the reading by a screen reader. */
    get readAt() { return msg("chrome-weather-readAt"); },
    /** The service's name, which links to it. */
    get service() { return msg("chrome-weather-service"); },
    sky: (sky: Sky) => msg(`chrome-weather-sky-${sky}`),
  },
  /** The model's state in the full screen's header. */
  modelState: {
    get starting() { return msg("chrome-modelState-starting"); },
    get downloading() { return msg("chrome-modelState-downloading"); },
    get stopped() { return msg("chrome-modelState-stopped"); },
    get degraded() { return msg("chrome-modelState-degraded"); },
    get down() { return msg("chrome-modelState-down"); },
    /** Under « en panne »: what brings the model back. */
    get downHint() { return msg("chrome-modelState-downHint"); },
  },
  telemetry: {
    /** The footer's telemetry, read by a screen reader as one group. */
    get label() { return msg("chrome-telemetry-label"); },
    get cpu() { return msg("chrome-telemetry-cpu"); },
    get gpu() { return msg("chrome-telemetry-gpu"); },
    get speed() { return msg("chrome-telemetry-speed"); },
    units: {
      get gigabytes() { return msg("chrome-telemetry-units-gigabytes"); },
      get tokensPerSecond() { return msg("chrome-telemetry-units-tokensPerSecond"); },
      get percent() { return msg("chrome-telemetry-units-percent"); }
    },
  },
  bridge: {
    /** Shown when the core's event feed does not open; its reason goes to the log. */
    get feedFailed() { return msg("chrome-bridge-feedFailed"); },
  },
  nav: {
    /** The way back to the full screen, from every other screen. */
    get back() { return msg("chrome-nav-back"); },
    get settings() { return msg("chrome-nav-settings"); },
    /** The gear while a downloaded update waits: it opens « Mises à jour ». */
    get settingsUpdate() { return msg("chrome-nav-settingsUpdate"); },
    get history() { return msg("chrome-nav-history"); },
    /** The corner's way to the orb, as Escape does. */
    get reduce() { return msg("chrome-nav-reduce"); },
    /** The full screen's corner button: only the orb and the words, and back. */
    get minimalView() { return msg("chrome-nav-minimalView"); },
    get showAll() { return msg("chrome-nav-showAll"); },
    /** The full screen's help: the keys, behind a small corner button. */
    get help() { return msg("chrome-nav-help"); },
    /** The reduced window's button, read by a screen reader. */
    get openFullscreen() { return msg("chrome-nav-openFullscreen"); },
    /** Shown when the window could not be switched. */
    get switchFailed() { return msg("chrome-nav-switchFailed"); },
  },
  keys: {
    /** The full screen's help panel, above its keys. */
    get title() { return msg("chrome-keys-title"); },
    /** Held in the window to speak. */
    ptt: {
      get keys() { return [msg("chrome-keys-ptt-keys-0")]; },
      get action() { return msg("chrome-keys-ptt-action"); }
    },
    /** Typing a letter opens the field (window key, always there). */
    type: {
      get keys() { return [msg("chrome-keys-type-keys-0")]; },
      get action() { return msg("chrome-keys-type-action"); }
    },
    /** Escape reduces the window to the orb (the tray's « Passer en mode orbe »). */
    reduce: {
      get keys() { return [msg("chrome-keys-reduce-keys-0")]; },
      get action() { return msg("chrome-keys-reduce-action"); }
    },
    /** Ctrl+E (Cmd+E on macOS), in the window. */
    get minimalView() { return msg("chrome-keys-minimalView"); },
    /** What each global shortcut does, beside its keys. */
    actions: {
      get wake() { return msg("chrome-keys-actions-wake"); },
      get pause() { return msg("chrome-keys-actions-pause"); },
      get stop() { return msg("chrome-keys-actions-stop"); },
    } satisfies Record<ShortcutAction, string>,
  },
  /** The core's notices, by the orb and on the full screen. */
  notices: {
    /** The live region's name, read by a screen reader. */
    get region() { return msg("chrome-notices-region"); },
    /** The word of a level that asks for attention, so it is not told by its color alone. */
    level: {
      get warning() { return msg("chrome-notices-level-warning"); },
      get error() { return msg("chrome-notices-level-error"); },
    } satisfies Partial<Record<NoticeLevel, string>>,
    /** The close button, read with the notice's text. */
    dismiss: (title: string) => msg("chrome-notices-dismiss", { title }),
    /** Shown on a notice whose command the core refused. */
    get refused() { return msg("chrome-notices-refused"); },
    /** Shown on a notice whose command never reached the core. */
    get unreachable() { return msg("shared-unreachable"); },
    /** The folded oldest notice's button, to read it whole. */
    get unfold() { return msg("chrome-notices-unfold"); },
    /** Notices past the ones shown: « 2 autres messages ». */
    more: (count: number) => msg("chrome-notices-more", { count }),
  },
  orb: {
    /** What the orb shows, read aloud by a screen reader (the mockup's captions). */
    states: {
      get rest() { return msg("chrome-orb-states-rest"); },
      get paused() { return msg("chrome-orb-states-paused"); },
      get listening() { return msg("chrome-orb-states-listening"); },
      get thinking() { return msg("chrome-orb-states-thinking"); },
      get speaking() { return msg("chrome-orb-states-speaking"); },
      get waiting() { return msg("chrome-orb-states-waiting"); },
      get waking() { return msg("chrome-orb-states-waking"); },
    } satisfies Record<OrbState, string>,
    /** At rest, while the microphone does not listen by itself. */
    closed: {
      get muted() { return msg("chrome-orb-closed-muted"); },
      get ptt() { return msg("chrome-orb-closed-ptt"); },
    } satisfies Record<Exclude<VoiceMode, "listen">, string>,
    /** What each state looks like, under the six orbs of the mockup's frame. */
    captions: {
      get rest() { return msg("chrome-orb-captions-rest"); },
      get paused() { return msg("chrome-orb-captions-paused"); },
      get listening() { return msg("chrome-orb-captions-listening"); },
      get thinking() { return msg("chrome-orb-captions-thinking"); },
      get speaking() { return msg("chrome-orb-captions-speaking"); },
      get waiting() { return msg("chrome-orb-captions-waiting"); },
      get waking() { return msg("chrome-orb-captions-waking"); },
    } satisfies Record<OrbState, string>,
    /** The mockup frame's title. */
    get statesTitle() { return msg("chrome-orb-statesTitle"); },
    /** Said by a screen reader at each wake (`listen.woke`). */
    get woke() { return msg("chrome-orb-woke"); },
    /** The orb's right-click menu, the tray icon's actions too. */
    menu: {
      /** The menu's name, read by a screen reader. */
      get label() { return msg("chrome-orb-menu-label"); },
      get open() { return msg("chrome-orb-menu-open"); },
      /** The listening item, as the tray icon's: pause, resume, or start. */
      get pause() { return msg("shared-pauseListening"); },
      get resume() { return msg("chrome-orb-menu-resume"); },
      get listen() { return msg("chrome-orb-menu-listen"); },
      get stop() { return msg("chrome-orb-menu-stop"); },
      get settings() { return msg("chrome-orb-menu-settings"); },
      get quit() { return msg("chrome-orb-menu-quit"); },
      /** The core refused an item. */
      get refused() { return msg("chrome-orb-menu-refused"); },
      /** « Écouter » while the microphone is cut, or in push to talk. */
      get closed() { return msg("chrome-orb-menu-closed"); },
      /** The item never reached the core. */
      get unsent() { return msg("chrome-orb-menu-unsent"); },
    },
  },
} as const;
