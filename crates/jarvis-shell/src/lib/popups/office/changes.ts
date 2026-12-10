// The Office surfaces' data (JAR-163), as the `office_changes` surface the
// core sends (JAR-169, ADR-0067): text and numbers only, never HTML. The
// plugin (jarvis.office, JAR-26 for Word, JAR-27 for PowerPoint and Excel)
// makes the changes and describes them; the HUD shows them. The view model
// here is the protocol's, mapped by `surface.ts`; the application's name for
// its buttons and the check's timing are the HUD's own.

import type { OfficeApp } from "../../protocol/OfficeApp";
import type { OfficeChangesPopup } from "../../protocol/OfficeChangesPopup";
import type { SlideRender } from "../../protocol/SlideRender";

/** Its name, as the buttons say it (« Voir dans Word »). */
export const officeAppNames: Record<OfficeApp, string> = {
  word: "Word",
  excel: "Excel",
  powerpoint: "PowerPoint",
};

/** Changes Jarvis made in a document, under the application's change tracking. */
export type OfficeChanges = Pick<OfficeChangesPopup, "app" | "document" | "changes">;

/** A slide Jarvis added, rendered and checked by the plugin. */
export type SlideRendered = SlideRender & { document: string };

/**
 * When the change rows come in, after their card opened: the mockup writes
 * each change into Word, then lists it (`.chg`, 1.45 s, then every 0.45 s,
 * in a card that enters at 0.3 s). Each row enters as the frame does.
 */
export const CHANGE_ROWS = Object.freeze({ firstMs: 1150, everyMs: 450 });

/** When row `index` starts to come in, after its card opened. */
export function changeRowAtMs(index: number): number {
  return CHANGE_ROWS.firstMs + index * CHANGE_ROWS.everyMs;
}
