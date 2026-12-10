// What the first launch shows of `models.state` (JAR-158): one row per part
// of the models Jarvis needs (a voice per language), the whole's progress in
// gigabytes and the core's time left. Pure: the screen only renders these.

import type { ModelInstall } from "../protocol/ModelInstall";
import type { ModelItem } from "../protocol/ModelItem";
import type { ModelPart } from "../protocol/ModelPart";
import { texts, type BadgeState } from "../texts";

/** One line of the models' list. */
export interface InstallRow {
  /** Stable across events: the part, or `voice-<lang>` for a voice. */
  key: string;
  /** « Modèle de langage », « Voix française »… */
  label: string;
  /** The part's state, the worst of its models. */
  state: BadgeState;
  /** Why it failed, when `state` is `error`. */
  reason: string | null;
  /** Bytes on disk of the part's models, those an earlier run kept included. */
  doneBytes: number;
  /** The part's whole size. */
  totalBytes: number;
}

/** The mockup's order: the language model, its vision part, listening, voices. */
const PARTS: readonly ModelPart[] = ["language", "vision", "listening", "voice"];

/** The rows of an installation, empty before the core has listed it. */
export function installRows(install: ModelInstall | null): InstallRow[] {
  const items = install?.items ?? [];
  const rows: InstallRow[] = [];
  for (const part of PARTS) {
    if (part !== "voice") {
      const group = items.filter((item) => item.part === part);
      if (group.length > 0) rows.push(groupRow(part, partLabel(part), group));
      continue;
    }
    // A voice is named by its language, as the mockup's « Voix française ».
    for (const lang of ["fr", "en"] as const) {
      const group = items.filter((item) => item.part === "voice" && item.lang === lang);
      if (group.length > 0) rows.push(groupRow(`voice-${lang}`, voiceLabel(lang), group));
    }
    const other = items.filter((item) => item.part === "voice" && item.lang === null);
    if (other.length > 0) rows.push(groupRow("voice", texts.onboarding.parts.voice, other));
  }
  return rows;
}

/**
 * One row from the models of a part: a failure wins (its reason is the
 * first), then every model ready, then one downloading, else waiting.
 */
function groupRow(key: string, label: string, items: ModelItem[]): InstallRow {
  const doneBytes = items.reduce((sum, item) => sum + item.doneBytes, 0);
  const totalBytes = items.reduce((sum, item) => sum + item.totalBytes, 0);
  for (const item of items) {
    if (item.status.state === "failed") {
      return { key, label, state: "error", reason: item.status.reason, doneBytes, totalBytes };
    }
  }
  if (items.every((item) => item.status.state === "ready")) {
    return { key, label, state: "ready", reason: null, doneBytes, totalBytes };
  }
  if (items.some((item) => item.status.state === "downloading")) {
    return { key, label, state: "working", reason: null, doneBytes, totalBytes };
  }
  return { key, label, state: "waiting", reason: null, doneBytes, totalBytes };
}

function partLabel(part: ModelPart): string {
  switch (part) {
    case "language":
      return texts.onboarding.parts.language;
    case "vision":
      return texts.onboarding.parts.vision;
    case "listening":
      return texts.onboarding.parts.listening;
    case "voice":
      return texts.onboarding.parts.voice;
  }
}

function voiceLabel(lang: "fr" | "en"): string {
  return lang === "fr" ? texts.onboarding.parts.voiceFr : texts.onboarding.parts.voiceEn;
}

const gigabytes = new Intl.NumberFormat("fr-FR", { maximumFractionDigits: 1 });

/** « 8,1 Go »: a number of bytes as the mockup writes a size. */
export function volumeText(bytes: number): string {
  return `${gigabytes.format(bytes / 1_000_000_000)} ${texts.telemetry.units.gigabytes}`;
}

/**
 * A row's bytes: « 7,4 Go sur 11,6 Go » while some are still to get, its
 * size alone once every model of the part is installed (JAR-268).
 */
export function rowSize(row: InstallRow): string {
  return row.doneBytes >= row.totalBytes
    ? volumeText(row.totalBytes)
    : texts.onboarding.size(volumeText(row.doneBytes), volumeText(row.totalBytes));
}

/**
 * The whole's progress in words, « 8,1 Go sur 13,4 Go »; `null` before the
 * core knows the models, so the screen says it is reading them instead.
 */
export function progressText(install: ModelInstall | null): string | null {
  if (install === null || install.totalBytes === 0) return null;
  return texts.onboarding.size(volumeText(install.doneBytes), volumeText(install.totalBytes));
}

/** The bar's share, 0 to 1; `undefined` while the total is unknown. */
export function progressValue(install: ModelInstall | null): number | undefined {
  if (install === null || install.totalBytes === 0) return undefined;
  return install.doneBytes / install.totalBytes;
}

/** The time left the core estimates, or the run's end; `null` when it says nothing. */
export function remainingText(install: ModelInstall | null): string | null {
  if (install === null) return null;
  switch (install.phase) {
    case "ready":
      return texts.onboarding.done;
    case "running":
      return install.remainingMs === null ? null : texts.onboarding.remaining(install.remainingMs);
    case "checking":
    case "paused":
    case "failed":
      return null;
  }
}

/** « Continuer » waits for the core to report every model ready. */
export function canContinue(install: ModelInstall | null): boolean {
  return install?.phase === "ready";
}
