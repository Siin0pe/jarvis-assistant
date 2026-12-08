// The Sources panel's pages (JAR-144, JAR-170): the pages read for the
// answer shown, which its tool results name as MCP `resource_link` content.

import type { TurnView } from "../../stores/hud";

/** One page read for the answer. */
export interface Source {
  /** Its title. */
  title: string;
  /** The site it comes from, as the mockup shows it: `jestjs.io`. */
  site: string;
}

/**
 * The web pages of `turn`'s results, in order, each address once. A link that
 * is not `http(s)` is not a page: a file the tool read stays out.
 */
export function sourcesOf(turn: TurnView | null): Source[] {
  const pages = new Map<string, Source>();
  for (const step of turn?.steps ?? []) {
    for (const part of step.result?.content ?? []) {
      if (part.type !== "resource_link") continue;
      const url = URL.parse(part.uri);
      if (url === null || (url.protocol !== "http:" && url.protocol !== "https:")) continue;
      if (!pages.has(url.href)) {
        pages.set(url.href, { title: part.title ?? part.name, site: url.hostname.replace(/^www\./, "") });
      }
    }
  }
  return [...pages.values()];
}
