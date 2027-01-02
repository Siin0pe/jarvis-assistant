// What « Fonctions » shows of each connection to a service online
// (ADR-0238): its state, why the core refused a command, its tools as the
// permission table reads them, and what its server says of its sign-in.
// Pure: the section and the window that adds one only render these.

import type { AccountInfo } from "../protocol/AccountInfo";
import type { AccountState } from "../protocol/AccountState";
import type { CatalogueEntry } from "../protocol/CatalogueEntry";
import type { CommandError } from "../protocol/CommandError";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { ConnectionFailure } from "../protocol/ConnectionFailure";
import type { ConnectionId } from "../protocol/ConnectionId";
import type { Connection } from "../protocol/Connection";
import type { ConnectionInfo } from "../protocol/ConnectionInfo";
import type { ConnectionMetadata } from "../protocol/ConnectionMetadata";
import type { ConnectionState } from "../protocol/ConnectionState";
import type { FoundServer } from "../protocol/FoundServer";
import type { PermissionSettings } from "../protocol/PermissionSettings";
import type { ToolPolicy } from "../protocol/ToolPolicy";
import { language } from "../language.svelte";
import { localized } from "../localized";
import { texts } from "../texts";
import { level } from "./tools";

/** The key of a plugin account in the list and the store: `pluginId/accountId`. */
export function accountKey(info: Pick<AccountInfo, "pluginId" | "accountId">): string {
  return `${info.pluginId}/${info.accountId}`;
}

/** What the page says of a plugin account's state, and whether it is a problem. */
export function accountLine(state: AccountState): { text: string; problem: boolean } {
  switch (state.status) {
    case "unlinked":
      return { text: texts.connections.accountUnlinked, problem: false };
    case "authorizing":
      return { text: texts.connections.authorizing, problem: false };
    case "linked":
      return { text: texts.connections.accountLinked, problem: false };
    case "failed":
      return { text: failureText(state.failure, false), problem: true };
  }
}

/** Why an `account.*` command was refused, for the user. */
export function accountRefusal(error: CommandError): string {
  switch (error.code) {
    case "unknown_account":
      return texts.connections.accountRefused.unknown;
    case "account_failed":
      return texts.connections.failures[error.failure];
    case "unavailable":
      return texts.connections.accountRefused.unavailable;
    default:
      return texts.connections.refused.other;
  }
}

/** What the page says of a connection's state, and whether it is a problem. */
export function connectionLine(state: ConnectionState, local = false): { text: string; problem: boolean } {
  switch (state.status) {
    case "disconnected":
      return { text: texts.connections.disconnected, problem: false };
    case "authorizing":
      return { text: texts.connections.authorizing, problem: false };
    case "connecting":
      return { text: texts.connections.connecting, problem: false };
    case "connected":
      return { text: texts.connections.connected, problem: false };
    case "failed":
      return { text: failureText(state.failure, local), problem: true };
  }
}

/** What failed: a local program is no service online. */
export function failureText(failure: ConnectionFailure, local: boolean): string {
  const own: Partial<Record<ConnectionFailure, string>> = local ? texts.connections.local.failures : {};
  return own[failure] ?? texts.connections.failures[failure];
}

/** What to do about it, after a connection that could not be made. */
export function adviceText(failure: ConnectionFailure, local: boolean): string {
  const own: Partial<Record<ConnectionFailure, string>> = local ? texts.connections.local.advice : {};
  return own[failure] ?? texts.connections.advice[failure];
}

/** Whether the connection's tools are the model's. */
export function isConnected(state: ConnectionState): boolean {
  return state.status === "connected";
}

/** Whether a sign-in or a connection is under way: the page waits for its end. */
export function isPending(state: ConnectionState): boolean {
  return state.status === "authorizing" || state.status === "connecting";
}

/**
 * The connections still recorded, each with its last state: the one
 * `connection.state` published, else the list's. One `connection.removed`
 * said is gone is left out.
 */
export function current(
  listed: readonly ConnectionInfo[],
  published: Readonly<Record<string, ConnectionState | null>>,
): ConnectionInfo[] {
  return listed.flatMap((info) => {
    const state = published[info.connection.id];
    if (state === null) return [];
    return [{ ...info, state: state ?? info.state }];
  });
}

/**
 * The connection ids the core published a state for that `listed` does
 * not hold: a connection added while the page is open, to read the list
 * again for.
 */
export function unlisted(
  listed: readonly ConnectionInfo[],
  published: Readonly<Record<string, ConnectionState | null>>,
): ConnectionId[] {
  const known = new Set(listed.map((info) => info.connection.id));
  return Object.entries(published).flatMap(([id, state]) => (state !== null && !known.has(id) ? [id] : []));
}

/**
 * The connected server's tools as the permission table reads them: none
 * only reads, its result is text from outside, and its default
 * permission is the effect the core published with it.
 */
export function connectionTools(state: ConnectionState): ToolPolicy[] {
  if (state.status !== "connected") return [];
  return state.tools.map((tool) => ({
    name: tool.name,
    effect: tool.effect,
    confirmWhen: null,
    shallow: false,
    summary: null,
    paths: [],
    ids: [],
    alwaysAllowBy: null,
    untrustedOutput: true,
    opens: [],
    suggestion: tool.suggestion,
  }));
}

/**
 * How many of a connection's tools the model may be given before the page
 * warns (proposed): the range of 30 to 50 tools past which a model picks its
 * tool less well, in Anthropic's tool search documentation (ADR-0236).
 */
export const MANY_TOOLS = 40;

/**
 * The warning a connection's page shows when more than [`MANY_TOOLS`] of its
 * tools are not set to « Jamais », `null` otherwise or while the
 * permissions are not read.
 */
export function manyToolsWarning(tools: readonly ToolPolicy[], settings: PermissionSettings | null): string | null {
  if (settings === null) return null;
  const given = tools.filter((tool) => level(settings, tool) !== "never").length;
  return given > MANY_TOOLS ? texts.connections.manyTools(given) : null;
}

/** Why a `connection.*` command was refused, for the user. */
export function connectionRefusal(error: CommandError): string {
  switch (error.code) {
    case "unknown_connection":
      return texts.connections.refused.unknown;
    case "connections_unavailable":
      return texts.connections.refused.unavailable;
    case "connection_exists":
      return texts.connections.dialog.exists;
    case "connection_not_confirmed":
      return texts.connections.local.notConfirmed;
    case "connection_failed":
      return texts.connections.failures[error.failure];
    default:
      return texts.connections.refused.other;
  }
}

const LOOPBACK = new Set(["localhost", "127.0.0.1", "[::1]"]);

/** Whether the server runs on this computer: a program, or a loopback address. */
export function isOnThisComputer(connection: Connection): boolean {
  if (connection.kind === "local") return true;
  if (!URL.canParse(connection.url)) return false;
  const { hostname } = new URL(connection.url);
  // The core takes the whole of 127.0.0.0/8 as the loopback.
  return LOOPBACK.has(hostname) || /^127(\.\d+){3}$/.test(hostname);
}

/**
 * The address typed, when the core can read it as a connection's: an
 * absolute `https` URL, or `http` on the loopback, with no user name,
 * password or fragment. `null` otherwise: the window asks for a whole
 * address instead of sending one the core cannot read.
 */
export function typedAddress(input: string): string | null {
  let url: URL;
  try {
    url = new URL(input.trim());
  } catch {
    return null;
  }
  const secure = url.protocol === "https:" || (url.protocol === "http:" && LOOPBACK.has(url.hostname));
  if (!secure || url.username !== "" || url.password !== "" || url.hash !== "") return null;
  return url.href;
}

/** Why a command got no other answer than `outcome`; `null` when it never reached the core. */
export function refusalOf(outcome: CommandOutcome | null): string {
  if (outcome === null) return texts.connections.refused.unreachable;
  return outcome.status === "rejected" ? connectionRefusal(outcome.error) : texts.connections.refused.other;
}

/** Whether what was typed is meant as an address rather than a service's name. */
export function looksLikeAddress(input: string): boolean {
  const text = input.trim();
  return text.includes("://") || /^([^\s/]+\.[^\s./]{2,}|localhost|[^\s/:]+:\d+)(\/\S*)?$/.test(text);
}

/** The catalogue's servers whose name, publisher or summary holds `query`; all of them when it is empty. */
export function matching(entries: readonly CatalogueEntry[], query: string): CatalogueEntry[] {
  const wanted = query.trim().toLowerCase();
  return entries.filter((entry) =>
    [localized(entry.name, language()), entry.publisher, localized(entry.summary, language())]
      .join(" ")
      .toLowerCase()
      .includes(wanted),
  );
}

/** The connection already recorded at this address, which the core would refuse to add again. */
export function addedAt(connections: readonly ConnectionInfo[], url: string): ConnectionInfo | null {
  return (
    connections.find((info) => info.connection.kind === "online" && info.connection.url === url) ?? null
  );
}

/** The catalogue's server at this address: a connection to it is that service. */
export function entryAt(entries: readonly CatalogueEntry[], url: string): CatalogueEntry | undefined {
  return entries.find((entry) => entry.url === url);
}

/** The longest name a connection may have. */
export const NAME_MAX = 80;

/**
 * `input` trimmed when the core can read it as a `ConnectionText`: non-empty,
 * at most [`NAME_MAX`] Unicode characters, no control character. `null` otherwise.
 */
export function connectionText(input: string): string | null {
  const text = input.trim();
  if (text === "" || [...text].length > NAME_MAX || /\p{Cc}/u.test(text)) return null;
  return text;
}

/** The name the window proposes for a server: its host, as long as a name may be. */
export function proposedName(address: string): string {
  return new URL(address).hostname.slice(0, NAME_MAX);
}

/** What the window draws of a connection it asked to connect. */
export type Following =
  | { kind: "waiting"; signingIn: boolean }
  | { kind: "connected" }
  | { kind: "failed"; failure: ConnectionFailure };

/**
 * `before` is the state held when the connect was asked: the core's events
 * follow its answer, so that state, and a sign-out on the way, still read as
 * waiting. `reopening` holds the window there while it signs out and in.
 */
export function following(state: ConnectionState, before: ConnectionState | null, reopening: boolean): Following {
  if (reopening) return { kind: "waiting", signingIn: false };
  if (state.status === "connected") return { kind: "connected" };
  if (state.status === "failed" && state !== before) return { kind: "failed", failure: state.failure };
  return { kind: "waiting", signingIn: state.status === "authorizing" };
}

/** The server the window is about to add: of the catalogue, given by its address, or found by a search. */
export type Service =
  | { kind: "known"; entry: CatalogueEntry }
  | { kind: "typed"; url: string; proposal: Proposal }
  | { kind: "found"; url: string; proposal: Proposal; server: FoundServer };

/** What the window shows of a server before it is added. */
export interface Proposal {
  /** Who signs the user in: the authorization server's host, or no sign-in. */
  signIn: string;
  /** It asks for an account. */
  account: boolean;
  /** The rights it asks, joined; `null` when it gives none. */
  scopes: string | null;
  /** Jarvis cannot register with its authorization server. */
  unsupported: boolean;
}

export function proposal(metadata: ConnectionMetadata): Proposal {
  const authorization = metadata.authorization;
  if (authorization === null) {
    return { signIn: texts.connections.dialog.noSignIn, account: false, scopes: null, unsupported: false };
  }
  return {
    signIn: issuerHost(authorization.issuer) ?? texts.connections.dialog.unknownSignIn,
    account: true,
    scopes: authorization.scopes.length > 0 ? authorization.scopes.join(", ") : null,
    unsupported: authorization.registration === "unsupported",
  };
}

function issuerHost(issuer: string | null): string | null {
  if (issuer === null) return null;
  try {
    return new URL(issuer).host;
  } catch {
    return issuer;
  }
}
