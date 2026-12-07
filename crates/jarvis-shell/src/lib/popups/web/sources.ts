// What the web search popup shows (JAR-161): the question, the answer with
// its numbered citations, and the sources. The core sends no such data yet:
// these types follow the `Sources` surface that JAR-169 proposes, and give
// way to the type generated from `jarvis-protocol` once it exists. Text and
// numbers only, never HTML.

/** A page the search found. */
export interface WebSource {
  /** The page's title, as the search service gave it. */
  title: string;
  /** The site, shown under the title (`brave.com`). */
  domain: string;
  /** The page's address, opened in the system's browser. */
  url: string;
  /** `false` for a page found but not read: the answer does not rest on it. */
  opened: boolean;
}

/** A run of the answer's text, or a citation of a source by its number (from 1). */
export type AnswerPart = { text: string } | { cite: number };

/** One web search and its answer. */
export interface WebAnswer {
  /** What the user asked. */
  question: string;
  /** What was sent to the search service. */
  query: string;
  /** The answer's paragraphs, each a sequence of parts. */
  answer: AnswerPart[][];
  /** The sources, numbered from 1 in this order. */
  sources: WebSource[];
}

/**
 * The address a source's link may carry: an `http:` or `https:` URL away
 * from this machine, else `null` and the source is shown without a link.
 * The shell opens nothing else either (`capabilities/default.json`): a
 * `javascript:` or `file:` address from a search result never reaches an
 * `href`, nor one of the HUD's own or a local service's.
 */
export function linkOf(url: string): string | null {
  let parsed: URL;
  try {
    parsed = new URL(url);
  } catch {
    return null;
  }
  if (parsed.protocol !== "https:" && parsed.protocol !== "http:") return null;
  return isLocal(parsed.hostname) ? null : parsed.href;
}

/** `localhost`, the HUD's `tauri.localhost`, a loopback address. */
function isLocal(hostname: string): boolean {
  return (
    hostname === "localhost" ||
    hostname.endsWith(".localhost") ||
    hostname === "[::1]" ||
    /^127\.\d+\.\d+\.\d+$/.test(hostname)
  );
}

/** The source a citation names, or `undefined` for a number out of range. */
export function citedSource(sources: readonly WebSource[], cite: number): WebSource | undefined {
  return Number.isInteger(cite) && cite >= 1 ? sources[cite - 1] : undefined;
}
