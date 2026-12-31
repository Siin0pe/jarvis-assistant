// The Sources panel's pages: the pages read for the
// answer shown, which its tool results name as MCP `resource_link` content.

import { linkOf } from "../../bridge/web-link";
import type { TurnView } from "../../stores/hud";

/** One page read for the answer. */
export interface Source {
  /** Its title. */
  title: string;
  /** The site it comes from, as the mockup shows it: `jestjs.io`. */
  site: string;
  /** The address a link to it may carry, `null` for a page of this computer or its network. */
  url: string | null;
  /** Whether the web search function read it: it then went over the internet. */
  searched: boolean;
  /** When its result came, for its entrance; `null` for a page drawn in place. */
  shownAtMs: number | null;
}

/** The rows the panel holds above the answer; the pages after are counted. */
const SOURCES_SHOWN = 6;

/**
 * The web pages of the results `turn` got, in order, each page once. A result
 * that failed or was refused read nothing, and a link that is not `http(s)`
 * is not a page: a file the tool read stays out.
 */
export function sourcesOf(turn: TurnView | null): Source[] {
  const pages = new Map<string, Source>();
  for (const step of turn?.steps ?? []) {
    if (step.result?.outcome !== "done") continue;
    for (const part of step.result.content) {
      if (part.type !== "resource_link") continue;
      const url = webAddress(part.uri);
      if (url === null) continue;
      const searched = step.call?.pluginId === "jarvis.websearch";
      const known = pages.get(url.href);
      if (known !== undefined) {
        known.searched ||= searched;
      } else {
        pages.set(url.href, {
          title: part.title?.trim() || part.name,
          site: url.hostname.replace(/^www\./, ""),
          // As written: a site that routes by `#` reads the section.
          url: linkOf(part.uri),
          searched,
          shownAtMs: step.endedAtMs ?? null,
        });
      }
    }
  }
  return [...pages.values()];
}

/** The pages the panel lists, and how many more were read. */
export function listedSources(sources: Source[]): { rows: Source[]; more: number } {
  return { rows: sources.slice(0, SOURCES_SHOWN), more: Math.max(0, sources.length - SOURCES_SHOWN) };
}

/** `uri` as the page it names, without its section, else `null`. */
function webAddress(uri: string): URL | null {
  // Not `URL.parse`, which an older system webview does not have.
  let url: URL;
  try {
    url = new URL(uri);
  } catch {
    return null;
  }
  if (url.protocol !== "http:" && url.protocol !== "https:") return null;
  url.hash = "";
  return url;
}
