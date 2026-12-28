// What « Mises à jour » shows, read from the core's `update.state` and
// settings. Pure: the section only renders these, and the core
// decides the update (ADR-0066).

import type { CommandError } from "../protocol/CommandError";
import type { UpdateState } from "../protocol/UpdateState";
import { dateFormat, numberFormat } from "../language.svelte";
import { texts } from "../texts";

/** The project's releases, where « Voir toutes les versions » goes. */
export const RELEASES_URL = "https://github.com/Siin0pe/jarvis-assistant/releases";

/** The downloading phase of an update. */
type Downloading = Extract<UpdateState, { phase: "downloading" }>;

const sizes = numberFormat({ maximumFractionDigits: 1 });
const checkedAt = dateFormat({ dateStyle: "long", timeStyle: "short" });

/** « 84 Mo »: a number of bytes as the mockup writes a package's size. */
export function sizeText(bytes: number): string {
  if (bytes >= 1_000_000_000) return texts.updates.size.gigabytes(sizes().format(bytes / 1_000_000_000));
  if (bytes >= 1_000_000) return texts.updates.size.megabytes(sizes().format(bytes / 1_000_000));
  if (bytes >= 1_000) return texts.updates.size.kilobytes(sizes().format(bytes / 1_000));
  return texts.updates.size.bytes(sizes().format(bytes));
}

/** The bar and the words of a download, `value` unknown when its size is. */
export function downloadProgress(state: Downloading): { value: number | undefined; valueText: string } {
  const done = sizeText(state.doneBytes);
  if (state.totalBytes === null || state.totalBytes <= 0) return { value: undefined, valueText: texts.updates.downloaded(done) };
  return {
    value: state.doneBytes / state.totalBytes,
    valueText: texts.updates.downloadedOf(done, sizeText(state.totalBytes)),
  };
}

/** A line of a release's notes, drawn as text, never as HTML. */
export type NoteBlock =
  | { kind: "list"; items: string[] }
  | { kind: "heading"; text: string }
  | { kind: "text"; text: string };

const ITEM = /^[-*+]\s+/;
const HEADING = /^#{1,6}\s+/;

/** Drops the Markdown marks of a line and leaves its words. */
function words(line: string): string {
  return line
    .replace(/!\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/(\*\*|__|`|~~)/g, "")
    .trim();
}

/**
 * The blocks of a release's notes, in their order: consecutive `-` lines are
 * one list, `#` lines a heading, everything else a paragraph. A tag such as
 * `<b>` stays text: the HUD never renders model or tool data as HTML.
 */
export function noteBlocks(markdown: string): NoteBlock[] {
  const blocks: NoteBlock[] = [];
  for (const raw of markdown.split(/\r?\n/)) {
    const line = raw.trim();
    if (line === "") continue;
    if (ITEM.test(line)) {
      const item = words(line.replace(ITEM, ""));
      const last = blocks.at(-1);
      if (last?.kind === "list") last.items.push(item);
      else blocks.push({ kind: "list", items: [item] });
    } else if (HEADING.test(line)) {
      blocks.push({ kind: "heading", text: words(line.replace(HEADING, "")) });
    } else {
      blocks.push({ kind: "text", text: words(line) });
    }
  }
  return blocks;
}

/** The time of the last check, as the language writes a date. */
export function checkedAtText(ms: number): string {
  return checkedAt().format(new Date(ms));
}

/** Why `update.check` or `update.install` was refused, for the user. */
export function commandRefusal(error: CommandError): string {
  switch (error.code) {
    case "unavailable":
      return texts.updates.refused.unavailable;
    default:
      return texts.updates.refused.other;
  }
}

/** Why `settings.update` was refused, for the user. */
export function settingsRefusal(error: CommandError): string {
  switch (error.code) {
    case "conflict":
      return texts.updates.refused.conflict;
    case "invalid_argument":
      return texts.updates.refused.invalid;
    default:
      return texts.updates.refused.other;
  }
}
