// The first launch: its autostart question, its models, the journey's frame
// and the steps' words. Part of `texts`.

import { msg } from "../language.svelte";
import type { Lang } from "../protocol/Lang";
import type { ModelFailure } from "../protocol/ModelFailure";
import { onboardingTexts } from "./onboarding";

export const firstLaunch = {
  autostart: {
    get title() { return msg("first-launch-autostart-title"); },
    /** What opens, by system: Windows puts a new icon under the clock's arrow, and Wayland places the orb itself. */
    help: {
      get windows() { return msg("first-launch-autostart-help-windows"); },
      get macos() { return msg("first-launch-autostart-help-macos"); },
      get linux() { return msg("first-launch-autostart-help-linux"); },
    },
    /** The first launch's question. */
    get question() { return msg("first-launch-autostart-question"); },
    get yes() { return msg("first-launch-autostart-yes"); },
    get no() { return msg("first-launch-autostart-no"); },
    get accepted() { return msg("first-launch-autostart-accepted"); },
    get declined() { return msg("first-launch-autostart-declined"); },
    /** A development build, or no core. */
    get unavailable() { return msg("first-launch-autostart-unavailable"); },
    get loadFailed() { return msg("first-launch-autostart-loadFailed"); },
    get changeFailed() { return msg("first-launch-autostart-changeFailed"); },
    /** The system answers with the position it had. */
    get kept() { return msg("first-launch-autostart-kept"); },
    get unreachable() { return msg("first-launch-autostart-unreachable"); },
    get retry() { return msg("first-launch-autostart-retry"); },
  },
  /** The models' download. */
  onboarding: {
    /** The progress bar's accessible name. */
    get download() { return msg("first-launch-onboarding-download"); },
    /** « 8,1 Go sur 13,4 Go »; each size already carries its unit. */
    size: (done: string, total: string) => msg("first-launch-onboarding-size", { done, total }),
    /**
     * The core's time left, in words: « environ 3 minutes ». Rounded to the
     * minute past one, so a short wait reads as one; the core omits it until
     * its speed is measured.
     */
    remaining: (ms: number) => {
      if (ms < 60_000) return msg("first-launch-onboarding-seconds", { count: Math.max(1, Math.round(ms / 1_000)) });
      if (ms < 3_600_000) return msg("first-launch-onboarding-minutes", { count: Math.max(1, Math.round(ms / 60_000)) });
      const hours = Math.floor(ms / 3_600_000);
      const minutes = Math.round((ms % 3_600_000) / 60_000);
      return minutes === 0
        ? msg("first-launch-onboarding-hours", { hours })
        : msg("first-launch-onboarding-hoursMinutes", { hours, minutes });
    },
    /** Before the core has listed what is installed. */
    get checking() { return msg("first-launch-onboarding-checking"); },
    /** The whole run ended. */
    get done() { return msg("first-launch-onboarding-done"); },
    get paused() { return msg("first-launch-onboarding-paused"); },
    /** Stops the download at the byte reached (`models.pause`). */
    get pause() { return msg("first-launch-onboarding-pause"); },
    get resume() { return msg("first-launch-onboarding-resume"); },
    get retry() { return msg("first-launch-onboarding-retry"); },
    /**
     * The retry under the list, read by a screen reader: the visible word
     * stays « Réessayer ». The core resumes every model not installed.
     */
    get retryAll() { return msg("first-launch-onboarding-retryAll"); },
    /** The state line when a run ended with a failed model. */
    get stopped() { return msg("first-launch-onboarding-stopped"); },
    /** A command the core never received (the bridge is down). */
    get unreachable() { return msg("shared-unreachable"); },
    /** Why a model, or the whole installation, failed: what to do about it. */
    failures: {
      get server() { return msg("first-launch-onboarding-failures-server"); },
      get damaged() { return msg("first-launch-onboarding-failures-damaged"); },
      get disk_full() { return msg("first-launch-onboarding-failures-disk_full"); },
      get busy() { return msg("first-launch-onboarding-failures-busy"); },
      get folder() { return msg("first-launch-onboarding-failures-folder"); },
      get other() { return msg("first-launch-onboarding-failures-other"); },
    } satisfies Record<ModelFailure, string>,
    /** A pause, a resume or a retry the core refused. */
    get commandRefused() { return msg("first-launch-onboarding-commandRefused"); },
    parts: {
      get language() { return msg("first-launch-onboarding-parts-language"); },
      get vision() { return msg("first-launch-onboarding-parts-vision"); },
      get listening() { return msg("first-launch-onboarding-parts-listening"); },
      get voice() { return msg("first-launch-onboarding-parts-voice"); },
      get tools() { return msg("first-launch-onboarding-parts-tools"); },
      voiceOf: (language: Lang) => msg(`first-launch-onboarding-parts-voice-${language}`),
    },
  },
  /** The first-launch journey's frame and its steps. */
  journey: onboardingTexts,
} as const;
