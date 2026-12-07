// The history's list (JAR-156): the conversations `history.list` gives,
// one page at a time, for the search typed. Only what the core answered is
// shown: a search sent while another was on its way replaces it, and the
// late answer of the older one is dropped.

import type { Send } from "../bridge/send";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { HistoryCursor } from "../protocol/HistoryCursor";
import type { SessionSummary } from "../protocol/SessionSummary";

/**
 * Sessions asked for per page: about two screens of the list, so a page
 * fills the column and the next one loads before the user reaches its end.
 * Within `HISTORY_PAGE_MAX` (100); the demo's fixture pages by the same
 * number (`jarvis-protocol`'s `DEMO_PAGE_SIZE`, checked by a test).
 */
export const HISTORY_PAGE_SIZE = 20;

/** Why the history could not be read. */
export type ListFailure =
  /** The core cannot read its store (`history_unavailable`). */
  | "unavailable"
  /** Any other refusal, or no core to ask. */
  | "failed";

/** The page of an outcome, or why there is none. */
function pageOf(outcome: CommandOutcome): { sessions: SessionSummary[]; next: HistoryCursor | null } | ListFailure {
  if (outcome.status === "sessions") return { sessions: outcome.sessions, next: outcome.next };
  if (outcome.status === "rejected" && outcome.error.code === "history_unavailable") return "unavailable";
  return "failed";
}

/** The search sent for `text`: `null` for nothing but spaces. */
export function queryOf(text: string): string | null {
  const query = text.trim();
  return query === "" ? null : query;
}

/** The conversations listed for the current search. */
export class HistoryList {
  /** The sessions of the pages loaded, newest first. */
  sessions: SessionSummary[] = $state([]);
  /** The search the sessions answer; `null` for all of them. */
  query: string | null = $state(null);
  /** Where the next page starts; `null` once the last one is loaded. */
  next: HistoryCursor | null = $state(null);
  /** The first page of a search is on its way. */
  loading = $state(false);
  /** A following page is on its way. */
  loadingMore = $state(false);
  /** Why the first page could not be read; `null` when it was. */
  failure: ListFailure | null = $state(null);
  /** Why the last following page could not be read; `null` when it was. */
  moreFailure: ListFailure | null = $state(null);
  /** Counts the searches, so an older one's late answer is dropped. */
  #search = 0;

  constructor(private readonly send: Send) {}

  /** Lists the first page of the conversations matching `text`. */
  async search(text: string): Promise<void> {
    const search = ++this.#search;
    const query = queryOf(text);
    this.query = query;
    this.loading = true;
    this.loadingMore = false;
    this.moreFailure = null;
    const page = await this.#ask(query, null);
    if (search !== this.#search) return;
    this.loading = false;
    if (typeof page === "string") {
      this.failure = page;
      this.sessions = [];
      this.next = null;
      return;
    }
    this.failure = null;
    this.sessions = page.sessions;
    this.next = page.next;
  }

  /**
   * Adds the next page, when there is one and nothing else is loading;
   * called again when the end of the list comes into view.
   */
  async more(): Promise<void> {
    const after = this.next;
    if (after === null || this.loading || this.loadingMore) return;
    const search = this.#search;
    this.loadingMore = true;
    this.moreFailure = null;
    const page = await this.#ask(this.query, after);
    if (search !== this.#search) return;
    this.loadingMore = false;
    if (typeof page === "string") {
      this.moreFailure = page;
      return;
    }
    this.sessions = [...this.sessions, ...page.sessions];
    this.next = page.next;
  }

  async #ask(query: string | null, after: HistoryCursor | null) {
    try {
      return pageOf(await this.send({ type: "history.list", query, after, limit: HISTORY_PAGE_SIZE }));
    } catch (e: unknown) {
      // No core to ask (outside Tauri): said as a failure, logged for the developer.
      console.error("history.list did not reach the core", e);
      return "failed" as const;
    }
  }
}
