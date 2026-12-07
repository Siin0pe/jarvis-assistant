// The Office surfaces' data (JAR-163), as JAR-169 proposes the
// `office_changes` surface: text and numbers only, never HTML. The plugin
// (jarvis.office, JAR-26 for Word, JAR-27 for PowerPoint and Excel) makes
// the changes and describes them; the HUD shows them. These give way to the
// generated protocol types once JAR-169 is built.

/** The Office application a document opens in. */
export type OfficeApp = "word" | "excel" | "powerpoint";

/** Its name, as the buttons say it (« Voir dans Word »). */
export const officeAppNames: Record<OfficeApp, string> = {
  word: "Word",
  excel: "Excel",
  powerpoint: "PowerPoint",
};

/** Changes Jarvis made in a document, under the application's change tracking. */
export interface OfficeChanges {
  app: OfficeApp;
  /** The file's name (« Rapport T4.docx »). */
  document: string;
  /** One sentence per change, in the document's order. */
  changes: string[];
}

/** A slide Jarvis added, rendered and checked by the plugin. */
export interface SlideRendered {
  /** The presentation's file name (« Revue T4.pptx »). */
  document: string;
  /** The slide's number, from 1. */
  slide: number;
  /** The render, as an address the HUD's policy allows (`'self'` or `data:`). */
  image: string;
  /** What the render shows, read by a screen reader. */
  alt: string;
  /** What the check found (« aucun texte qui déborde »). */
  verdict: string;
}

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
