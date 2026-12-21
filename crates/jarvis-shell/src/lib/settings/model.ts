// What the model section shows, read from the core's answers and events.
// Pure: the section only renders these.

import type { CatalogueModel } from "../protocol/CatalogueModel";
import type { CommandError } from "../protocol/CommandError";
import type { InstallPhase } from "../protocol/InstallPhase";
import type { ModelHealth } from "../protocol/ModelHealth";
import type { ModelInstall } from "../protocol/ModelInstall";
import type { ModelProfile } from "../protocol/ModelProfile";
import type { ModelProfileId } from "../protocol/ModelProfileId";
import { volumeText } from "../screens/volume";
import { texts } from "../texts";

/** One card of the model choice. */
export interface ProfileCard {
  /** The profile's name, sent back by `profile.select`. */
  value: string;
  title: string;
  description: string;
}

/** The file name of a model without its `.gguf` extension. */
function modelName(file: string): string {
  return file.replace(/\.gguf$/i, "");
}

/**
 * The card of `profile`, by its `origin`. A profile of the catalogue shows as
 * the journey's model step shows it: its title, what it is for, the model's
 * name and its download, so no internal id reaches the user (ADR-0087). A
 * brought GGUF file shows its own file name. A profile written by hand in
 * `config.toml` shows the name the user gave it and its model file name.
 */
export function profileCard(profile: ModelProfile, catalogue: readonly CatalogueModel[] = []): ProfileCard {
  switch (profile.origin.kind) {
    case "brought":
      return {
        value: profile.name,
        title: modelName(profile.model),
        description: texts.model.custom,
      };
    case "catalogue": {
      const model = catalogue.find((known) => known.profile === profile.name);
      if (model !== undefined) {
        const step = texts.journey.modelStep;
        return {
          value: profile.name,
          title: step.title(model.name, model.strength),
          description: `${step.strengths[model.strength]} ${step.detail(step.memory(model.cardGib), volumeText(model.downloadBytes))}`,
        };
      }
      return {
        value: profile.name,
        title: modelName(profile.model),
        description: texts.model.local,
      };
    }
    case "manual":
      return {
        value: profile.name,
        title: profile.name,
        description: modelName(profile.model),
      };
  }
}

/** The `models.lock` ids a profile requires; empty for brought or manual profiles. */
function profileModelIds(profile: ModelProfile): string[] {
  if (profile.origin.kind !== "catalogue") return [];
  return profile.origin.mmprojId != null
    ? [profile.origin.modelId, profile.origin.mmprojId]
    : [profile.origin.modelId];
}

/** Where a profile's own model files stand in `models.state`. */
export type ProfileFiles =
  | { kind: "ready" }
  | { kind: "checking" }
  | { kind: "install"; install: ModelInstall; badge: "working" | "waiting" | "error" };

/**
 * Narrows `models.state` to `profile`'s own catalogue files (matched by
 * `modelId`, never by part, since right after a switch the list still holds
 * the previous profile's model). Brought and manual profiles need no download
 * and only wait on the server.
 */
export function profileFiles(profile: ModelProfile, install: ModelInstall | null): ProfileFiles {
  const ids = profileModelIds(profile);
  if (ids.length === 0) return { kind: "ready" };
  if (install === null) return { kind: "checking" };

  const items = install.items.filter((item) => ids.includes(item.modelId));
  if (install.phase === "checking" || !ids.every((id) => items.some((item) => item.modelId === id))) {
    if (install.phase === "failed" && install.error !== null) {
      return {
        kind: "install",
        badge: "error",
        install: {
          phase: "failed",
          items: [],
          doneBytes: 0,
          totalBytes: 0,
          remainingMs: null,
          error: install.error,
        },
      };
    }
    return { kind: "checking" };
  }
  if (items.every((item) => item.status.state === "ready")) return { kind: "ready" };

  const doneBytes = items.reduce((sum, item) => sum + item.doneBytes, 0);
  const totalBytes = items.reduce((sum, item) => sum + item.totalBytes, 0);
  const hasDownloading = items.some((item) => item.status.state === "downloading");
  // `remainingMs` covers every waiting or downloading model of the run: hide
  // it while another model (voice, listening) is still in the queue.
  const otherPending = install.items.some(
    (item) =>
      !ids.includes(item.modelId) && (item.status.state === "downloading" || item.status.state === "waiting"),
  );
  const phase: InstallPhase =
    install.phase === "paused" ? "paused" : install.phase === "running" ? "running" : "failed";
  const remainingMs = phase === "running" && hasDownloading && !otherPending ? install.remainingMs : null;
  const badge = phase === "running" ? "working" : phase === "paused" ? "waiting" : "error";

  return {
    kind: "install",
    badge,
    install: { phase, items, doneBytes, totalBytes, remainingMs, error: install.error },
  };
}

/** Everything the core reports that determines a card's displayed state. */
export interface CardContext {
  active: ModelProfileId | null;
  pending: ModelProfileId | null;
  health: ModelHealth | null;
  install: ModelInstall | null;
  /**
   * The active profile's files just finished downloading while the previous
   * server still reported `ready`; hold « Chargement du modèle… » until the
   * server actually starts restarting.
   */
  awaitingRestart?: boolean;
}

/** What one profile card displays (badge and optional detail block below it). */
export type CardState =
  | { kind: "idle" }
  | { kind: "active" }
  | { kind: "pending" }
  | { kind: "checking" }
  | { kind: "downloading"; install: ModelInstall; badge: "working" | "waiting" | "error" }
  | { kind: "loading"; text: string; share?: number }
  | { kind: "problem"; text: string };

/**
 * Derives the visible state of `profile`'s card from the active/pending
 * profile, the profile's files in `models.state`, and `model.health`.
 * « Actif » is shown only once both the profile's files and the server are ready.
 */
export function cardState(profile: ModelProfile, context: CardContext): CardState {
  const { active, pending, health, install, awaitingRestart = false } = context;
  const switching = pending !== null && pending !== active;

  if (switching && profile.name === pending) {
    if (health?.state === "starting") {
      return { kind: "loading", text: texts.model.restarting };
    }
    if (health?.state === "downloading") {
      return {
        kind: "loading",
        text: texts.model.downloading,
        share: health.totalBytes ? health.doneBytes / health.totalBytes : undefined,
      };
    }
    return { kind: "pending" };
  }

  if (profile.name !== active) return { kind: "idle" };

  if (switching) {
    // The old profile keeps « Actif » only while its server still answers.
    if (health?.state === "ready" && profileFiles(profile, install).kind === "ready") {
      return { kind: "active" };
    }
    return { kind: "idle" };
  }

  const files = profileFiles(profile, install);
  if (files.kind === "checking") return { kind: "checking" };
  if (files.kind === "install") {
    return { kind: "downloading", install: files.install, badge: files.badge };
  }

  if (awaitingRestart && health?.state === "ready") {
    return { kind: "loading", text: texts.model.restarting };
  }

  if (health === null) return { kind: "checking" };
  switch (health.state) {
    case "ready":
      return { kind: "active" };
    case "starting":
      return { kind: "loading", text: texts.model.restarting };
    case "downloading":
      return {
        kind: "loading",
        text: texts.model.downloading,
        share: health.totalBytes ? health.doneBytes / health.totalBytes : undefined,
      };
    case "stopped":
      return { kind: "problem", text: texts.model.stopped };
    case "degraded":
      return { kind: "problem", text: texts.model.degraded };
    case "down":
      return { kind: "problem", text: texts.model.down };
  }
}

/** The model server's state while it is not simply running. */
export type ModelStatus =
  | { kind: "progress"; text: string; share?: number }
  | { kind: "problem"; text: string };

/** What the section says of the model server: nothing while it runs. */
export function modelStatus(health: ModelHealth | null): ModelStatus | null {
  if (health === null) return null;
  switch (health.state) {
    case "ready":
      return null;
    case "starting":
      return { kind: "progress", text: texts.model.restarting };
    case "downloading":
      return {
        kind: "progress",
        text: texts.model.downloading,
        share: health.totalBytes ? health.doneBytes / health.totalBytes : undefined,
      };
    case "stopped":
      return { kind: "problem", text: texts.model.stopped };
    case "degraded":
      return { kind: "problem", text: texts.model.degraded };
    case "down":
      return { kind: "problem", text: texts.model.down };
  }
}

/**
 * Why `profile.select` was refused, for the user. The core refuses a second
 * switch while one runs with `invalid_argument` (`ProfileManager::select`).
 */
export function refusalText(error: CommandError): string {
  switch (error.code) {
    case "invalid_argument":
      return texts.model.refused.busy;
    case "unknown_profile":
      return texts.model.refused.unknown(error.profile);
    default:
      return texts.model.refused.other;
  }
}
