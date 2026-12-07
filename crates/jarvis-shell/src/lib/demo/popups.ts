// The popup frame's demo (JAR-160): one page per surface the next tickets
// build, `?demo=popup_<surface>`, each with the mockup's heading and privacy
// line. Their content comes with JAR-161 to JAR-163, and their data with the
// core's popup surfaces (JAR-169's proposal). The screen and the file
// (JAR-162) have pages of their own, with their mockups' data. Dev only.

import type { FileChange } from "../popups/file/change";
import type { LookRect, ScreenAnswer } from "../popups/screen/look";
import type { PopupPlacement } from "../popups/PopupFrame.svelte";
import type { WebAnswer } from "../popups/web/sources";

/** What the frame shows for one surface, taken from its mockup. */
export interface PopupSample {
  placement: PopupPlacement;
  width?: number;
  title: string;
  subtitle?: string;
  privacy?: string;
  /** The ticket that builds the surface's content. */
  ticket: string;
}

/** The surfaces of `Popup*.dc.html`, by `?demo=popup_<name>`. */
export const popupSamples = {
  // PopupEmail: the template to complete.
  email: {
    placement: "center",
    title: "Modèle d'e-mail : Retard de livraison",
    privacy: "Jarvis n'envoie rien : le message s'ouvre dans ta messagerie.",
    ticket: "JAR-163",
  },
  // PopupOffice: the tracked changes, beside Word; the mockup has no
  // privacy line, and the frame shows none.
  office: {
    placement: "side",
    width: 448,
    title: "3 modifications dans Rapport T4.docx",
    subtitle: "En suivi des modifications. Mise en forme d'origine conservée.",
    ticket: "JAR-163",
  },
} satisfies Record<string, PopupSample>;

/**
 * A surface of the demo: one drawn by the frame alone from its sample, or
 * the web search (`?demo=popup_web`), drawn by `WebSearchPopup` from
 * `webSample` (JAR-161).
 */
export type PopupSurface = keyof typeof popupSamples | "web";

/** The demo's timeline, in ms on the demo clock: opens, then closes. */
export const POPUP_TIMELINE = Object.freeze({ openAtMs: 300, closeAtMs: 3000 });

/** `PopupWeb`'s search, its answer and its four sources (JAR-161). */
export const webSample: WebAnswer = {
  question: "Quels serveurs MCP de recherche web gratuits peut-on brancher ?",
  query: "serveur MCP recherche web gratuit",
  answer: [
    [
      { text: "Deux options tiennent la route sans frais. L'API de Brave a une offre gratuite avec un quota mensuel" },
      { cite: 1 },
      { text: ". SearXNG s'héberge soi-même et ne dépend d'aucun compte" },
      { cite: 2 },
      { text: "." },
    ],
    [{ text: "Les deux existent déjà comme serveurs MCP dans la liste de référence" }, { cite: 3 }, { text: "." }],
  ],
  sources: [
    { title: "Brave Search API, offres et quotas", domain: "brave.com", url: "https://brave.com/search/api/", opened: true },
    { title: "SearXNG, installation", domain: "docs.searxng.org", url: "https://docs.searxng.org/admin/installation.html", opened: true },
    {
      title: "Serveurs MCP de référence",
      domain: "github.com",
      url: "https://github.com/modelcontextprotocol/servers",
      opened: true,
    },
    { title: "Comparatif de moteurs pour agents", domain: "example.org", url: "https://example.org/comparatif", opened: false },
  ],
};

/**
 * The web search demo's timeline, longer than the others: once its sources
 * are in (2.5 s), each citation is pointed at in turn, then none, then the
 * popup closes; the bench's GIF steps it (6 s at most).
 */
export const WEB_TIMELINE = Object.freeze({
  openAtMs: 300,
  points: Object.freeze([
    { atMs: 2800, cite: 1 },
    { atMs: 3500, cite: 2 },
    { atMs: 4200, cite: 3 },
    { atMs: 4900, cite: null },
  ]),
  closeAtMs: 5400,
});

/** The citation the web demo points at, at `nowMs` of its timeline. */
export function pointedAt(nowMs: number): number | null {
  let cite: number | null = null;
  for (const point of WEB_TIMELINE.points) if (nowMs >= point.atMs) cite = point.cite;
  return cite;
}

/**
 * `PopupEcran`'s look (JAR-162): the chart window behind, the area drawn
 * over it, and what Jarvis answered. The window and the whole screen are
 * the other modes' areas, on the demo's 1440 × 900 page.
 */
export const screenSample = Object.freeze({
  areas: Object.freeze({
    zone: { x: 112, y: 130, width: 728, height: 340 },
    window: { x: 80, y: 72, width: 800, height: 540 },
    screen: { x: 0, y: 0, width: 1440, height: 900 },
  } satisfies Record<string, LookRect>),
  answer: {
    question: "Qu'est-ce qui cloche sur ce graphique ?",
    answer:
      "La dernière barre chute nettement par rapport aux cinq précédentes et n'a pas de période indiquée. Vérifie que le mois est complet avant de comparer.",
  } satisfies ScreenAnswer,
});

/**
 * The screen demo's timeline, stopped at `&t=`: the area is shown at once,
 * its toolbar comes in, « Regarder » is pressed, Jarvis looks (one sweep of
 * the scan line, 2.4 s), then answers; the bench's GIF steps it.
 */
export const SCREEN_TIMELINE = Object.freeze({ lookAtMs: 800, answerAtMs: 3200 });

/** How long the running demo takes to answer after « Regarder ». */
export const SCREEN_LOOK_MS = SCREEN_TIMELINE.answerAtMs - SCREEN_TIMELINE.lookAtMs;

/** `PopupFichier`'s change (JAR-162): lines 13 to 15 of jest.config.js, the timeout raised. */
export const fileSample: FileChange = {
  file: "jest.config.js",
  folder: "~/projets/api",
  changedAtMs: 0,
  lines: [
    { kind: "kept", oldNumber: 13, newNumber: 13, text: "  testEnvironment: 'node'," },
    { kind: "removed", oldNumber: 14, text: "  testTimeout: 5000," },
    { kind: "added", newNumber: 14, text: "  testTimeout: 20000," },
    { kind: "kept", oldNumber: 15, newNumber: 15, text: "  setupFiles: ['./test/setup.js']," },
  ],
};

/**
 * The file demo's timeline, stopped at `&t=`: the popup opens (the mockup's
 * 0.2 s), its lines flash in, « Annuler la modification » is pressed, the
 * plugin restores the file, then the popup closes; the bench's GIF steps it.
 */
export const FILE_TIMELINE = Object.freeze({ openAtMs: 200, undoAtMs: 3000, undoneAtMs: 3600, closeAtMs: 5600 });

/** How long the running demo's plugin takes to restore the file. */
export const FILE_UNDO_MS = FILE_TIMELINE.undoneAtMs - FILE_TIMELINE.undoAtMs;
