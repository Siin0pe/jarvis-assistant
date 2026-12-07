// « Fichier modifié » (`PopupFichier`, JAR-162): a change Jarvis made to a
// file, its lines, and its undo. The diff is computed by the files plugin or
// the core (JAR-23), never by the HUD: the HUD shows the lines it is given.
// Its motion is a pure function of the HUD's clock, as the frame's.

import { texts } from "../../texts";
import { cubicBezier, easeOut as undoEase } from "../motion";

/** A line of the diff: kept around the change, removed, or added. */
export type DiffLineKind = "kept" | "removed" | "added";

/**
 * One line of the diff, with its numbers: a kept line has one in the file
 * before the change and one after, a removed line only the first, an added
 * line only the second.
 */
export type DiffLine =
  | { kind: "kept"; oldNumber: number; newNumber: number; text: string }
  | { kind: "removed"; oldNumber: number; text: string }
  | { kind: "added"; newNumber: number; text: string };

/**
 * The number a line shows: in the changed file, or once the change is
 * undone in the file as it was (an added line, folded away, keeps its own).
 */
export function lineNumber(line: DiffLine, undone: boolean): number {
  switch (line.kind) {
    case "kept":
      return undone ? line.oldNumber : line.newNumber;
    case "removed":
      return line.oldNumber;
    case "added":
      return line.newNumber;
  }
}

/** The change, as the plugin reports it. */
export interface FileChange {
  /** The file's name (« jest.config.js »). */
  file: string;
  /** The folder that holds it, as the user knows it (« ~/projets/api »). */
  folder: string;
  /** When the change was written, on the HUD's clock. */
  changedAtMs: number;
  lines: DiffLine[];
}

/**
 * Where the change stands: written, being undone (the plugin restores the
 * copy it kept), or undone, `atMs` on the HUD's clock.
 */
export type FileChangeStatus = { kind: "applied" } | { kind: "undoing" } | { kind: "undone"; atMs: number };

/**
 * The lines' flash (`.ln` of `PopupFichier.dc.html`): each line comes in
 * 0.5 s, from transparent and 2.2 times as bright, its opacity full at 40 %;
 * the first 0.65 s after the popup opened, then every 0.25 s.
 */
export const FLASH = Object.freeze({ firstMs: 650, stepMs: 250, durationMs: 500, brightness: 2.2, opaqueAt: 0.4 });

const easeOut = cubicBezier(0.25, 0.1, 0.25, 1);

/** A line's opacity and brightness (`filter: brightness()`). */
export interface LineFlash {
  opacity: number;
  brightness: number;
}

const LINE_AT_REST: LineFlash = Object.freeze({ opacity: 1, brightness: 1 });

/** Line `index`'s flash, `elapsedMs` after its popup opened; at rest with `reducedMotion`. */
export function lineFlash(index: number, elapsedMs: number, reducedMotion: boolean): LineFlash {
  const t = elapsedMs - (FLASH.firstMs + FLASH.stepMs * index);
  if (reducedMotion || t >= FLASH.durationMs) return LINE_AT_REST;
  if (t <= 0) return { opacity: 0, brightness: FLASH.brightness };
  const p = t / FLASH.durationMs;
  // CSS eases each stretch between two keyframes: opacity has 0 % and 40 %,
  // the filter only 0 % and 100 %.
  const opacity = p >= FLASH.opaqueAt ? 1 : easeOut(p / FLASH.opaqueAt);
  return { opacity, brightness: FLASH.brightness + (1 - FLASH.brightness) * easeOut(p) };
}

/** How long after its popup opened `count` lines are all in place: at once with `reducedMotion`. */
export function linesSettledAfterMs(count: number, reducedMotion: boolean): number {
  return count === 0 || reducedMotion ? 0 : FLASH.firstMs + FLASH.stepMs * (count - 1) + FLASH.durationMs;
}

/**
 * The undo, which the mockups do not draw: the diff becomes the file as it
 * is again, in 0.5 s (`--duration-fade`'s order) on `--ease-out`: the added
 * lines fold away and the removed ones lose their mark.
 */
export const UNDO_MS = 500;

/** How far the undo is drawn at `nowMs`, 0 (the change) to 1 (the file as before); 1 at once with `reducedMotion`. */
export function undoProgress(status: FileChangeStatus, nowMs: number, reducedMotion: boolean): number {
  if (status.kind !== "undone") return 0;
  if (reducedMotion) return 1;
  return undoEase(Math.min(1, Math.max(0, (nowMs - status.atMs) / UNDO_MS)));
}

/**
 * When the change was written, as the subtitle says it: « il y a quelques
 * secondes » under a minute, then in minutes, then in hours.
 */
export function sinceText(changedAtMs: number, nowMs: number): string {
  const since = texts.popups.file.since;
  const seconds = Math.max(0, Math.floor((nowMs - changedAtMs) / 1000));
  if (seconds < 60) return since.seconds;
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return minutes === 1 ? since.minute : since.minutes(minutes);
  const hours = Math.floor(minutes / 60);
  return hours === 1 ? since.hour : since.hours(hours);
}
