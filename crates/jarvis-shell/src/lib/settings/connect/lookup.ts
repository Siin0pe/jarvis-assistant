// From what was typed to a server Jarvis can connect to: an address is read
// (`connection.inspect`), a name is searched for (`connection.search`,
// ADR-0238). Only the last read or search shows anything.

import type { CatalogueEntry } from "../../protocol/CatalogueEntry";
import type { Command } from "../../protocol/Command";
import type { CommandError } from "../../protocol/CommandError";
import type { CommandOutcome } from "../../protocol/CommandOutcome";
import type { ConnectionFailure } from "../../protocol/ConnectionFailure";
import type { FoundServer } from "../../protocol/FoundServer";
import { texts } from "../../texts";
import { connectionText, entryAt, proposal, proposedName, refusalOf, type Proposal, type Service } from "../connections";
import type { View } from "./view";

/** What the search needs of its window. */
export interface LookupHost {
  /** Sends a command; `null` when it never reached the core. */
  ask: (command: Command) => Promise<CommandOutcome | null>;
  show: (view: View) => void;
  /** The name the server read is added under. */
  named: (name: string) => void;
  rights: (service: Service) => void;
  known: () => readonly CatalogueEntry[];
  /** Shows the connection already at `url`, if there is one. */
  alreadyAdded: (url: string, entry: CatalogueEntry | undefined) => boolean;
}

/** A failure's sentence as a title. */
export function heading(sentence: string): string {
  return sentence.replace(/\.$/, "");
}

function failureOf(error: CommandError): ConnectionFailure | null {
  return error.code === "connection_failed" ? error.failure : null;
}

export function createLookup(host: LookupHost) {
  const dialog = texts.connections.dialog;
  // The last address read or name searched, whose answer alone counts.
  let reading = 0;
  // The `connection.search` currently in flight in the core, if any.
  let activeSearch: number | null = null;
  // The stop of the last search, which the next one waits for: the core would
  // stop a search that reached it first.
  let stopping: Promise<unknown> = Promise.resolve();

  /** Whatever is being read or searched for no longer counts, and a running search stops. */
  function abandon(): void {
    reading += 1;
    if (activeSearch !== null) {
      activeSearch = null;
      stopping = host.ask({ type: "connection.search_cancel" });
    }
  }

  async function search(typed: string): Promise<void> {
    abandon();
    const asked = reading;
    // No connection could bear this name.
    if (connectionText(typed) === null) {
      host.show({ ...nothing(typed), again: null });
      return;
    }
    host.show({ kind: "searching", typed });
    await stopping;
    if (asked !== reading) return;
    activeSearch = asked;
    let outcome: CommandOutcome | null;
    try {
      outcome = await host.ask({ type: "connection.search", service: typed });
    } finally {
      if (activeSearch === asked) activeSearch = null;
    }
    if (asked !== reading) return;
    const again = { run: () => void search(typed), label: () => texts.connections.retry };
    if (outcome?.status !== "connection_search") {
      host.show({ kind: "unread", title: () => refusalOf(outcome), advice: () => dialog.unreadAdvice, again });
      return;
    }
    const { search: result } = outcome;
    switch (result.result) {
      case "found":
        if (result.servers.length === 1) void choose(typed, result.servers[0]);
        else host.show({ kind: "servers", typed, servers: result.servers });
        break;
      case "not_found":
        host.show(nothing(typed));
        break;
      case "registry_unreachable":
        host.show({
          kind: "unread",
          title: () => heading(texts.connections.failures.unreachable),
          advice: () => texts.connections.adviceBeforeAdding.unreachable,
          again,
        });
        break;
      case "cancelled":
        host.show({ kind: "choose" });
        break;
    }
  }

  function nothing(typed: string) {
    return {
      kind: "unread" as const,
      title: () => dialog.nothing(typed),
      advice: () => dialog.nothingAdvice,
      again: { run: () => void search(typed), label: () => dialog.searchAgain },
    };
  }

  /** Shows the server found, read first so that the account it asks is known. */
  async function choose(typed: string, server: FoundServer): Promise<void> {
    const entry = entryAt(host.known(), server.url);
    if (host.alreadyAdded(server.url, entry)) return;
    if (entry !== undefined) {
      host.show({ kind: "found", service: { kind: "known", entry } });
      return;
    }
    host.show({ kind: "searching", typed });
    await inspect(server.url, () => void choose(typed, server), true, (url, proposed) => {
      host.named(typed);
      host.show({ kind: "found", service: { kind: "found", url, proposal: proposed, server } });
    });
  }

  async function read(url: string): Promise<void> {
    const entry = entryAt(host.known(), url);
    if (host.alreadyAdded(url, entry)) return;
    if (entry !== undefined) return host.rights({ kind: "known", entry });
    host.show({ kind: "reading" });
    await inspect(url, () => void read(url), false, (url, proposed) => {
      host.named(proposedName(url));
      host.rights({ kind: "typed", url, proposal: proposed });
    });
  }

  /** Reads the server at `url`; `show`s it when Jarvis can connect to it, else says why not. */
  async function inspect(
    url: string,
    again: () => void,
    searched: boolean,
    show: (url: string, proposed: Proposal) => void,
  ): Promise<void> {
    const asked = ++reading;
    const outcome = await host.ask({ type: "connection.inspect", url });
    if (asked !== reading) return;
    if (outcome?.status === "connection_metadata") {
      const { metadata } = outcome;
      const proposed = proposal(metadata);
      if (proposed.unsupported) host.show({ kind: "unsupported", name: proposedName(metadata.url) });
      else show(metadata.url, proposed);
    } else if (outcome?.status === "rejected" && failureOf(outcome.error) === "authorization_unsupported") {
      host.show({ kind: "unsupported", name: proposedName(url) });
    } else host.show(unread(again, outcome, searched));
  }

  function unread(run: () => void, outcome: CommandOutcome | null, searched: boolean): View {
    const again = { run, label: () => texts.connections.retry };
    const failure = outcome?.status === "rejected" ? failureOf(outcome.error) : null;
    if (failure === null) {
      return { kind: "unread", title: () => refusalOf(outcome), advice: () => dialog.unreadAdvice, again };
    }
    // A server found has no address the user typed, to check or to read anew.
    const unchecked = searched && failure === "not_mcp";
    return {
      kind: "unread",
      title: () => heading(texts.connections.failures[failure]),
      advice: () => (unchecked ? dialog.unreadAdvice : texts.connections.adviceBeforeAdding[failure]),
      again: failure === "not_mcp" && !searched ? { run, label: () => dialog.readAgain } : again,
    };
  }

  return { abandon, search, choose, read };
}
