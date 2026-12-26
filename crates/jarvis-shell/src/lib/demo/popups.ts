// The web search popup's demo, `?demo=popup_web`: the mockup's search and
// its timeline. Dev only.

import type { WebAnswer } from "../popups/web/sources";

/** `PopupWeb`'s search, its answer and its four sources. */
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
