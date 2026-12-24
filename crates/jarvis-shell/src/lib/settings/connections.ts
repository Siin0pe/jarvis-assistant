// What « Fonctions » shows of each connection to a service online
// (ADR-0102): its state, why the core refused a command, its tools as the
// permission table reads them, and what its server says of its sign-in.
// Pure: the section and the window that adds one only render these.

import type { CommandError } from "../protocol/CommandError";
import type { ConnectionInfo } from "../protocol/ConnectionInfo";
import type { ConnectionMetadata } from "../protocol/ConnectionMetadata";
import type { ConnectionState } from "../protocol/ConnectionState";
import type { PermissionSettings } from "../protocol/PermissionSettings";
import type { ToolPolicy } from "../protocol/ToolPolicy";
import { texts } from "../texts";
import { level } from "./tools";

/** What the page says of a connection's state, and whether it is a problem. */
export function connectionLine(state: ConnectionState): { text: string; problem: boolean } {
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
      return { text: texts.connections.failures[state.failure], problem: true };
  }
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
    return [{ connection: info.connection, state: state ?? info.state }];
  });
}

/**
 * The connected server's tools as the permission table reads them: none
 * only reads, its result is text from outside, and its default
 * permission is the reason the core published with it.
 */
export function connectionTools(state: ConnectionState): ToolPolicy[] {
  if (state.status !== "connected") return [];
  return state.tools.map((tool) => ({
    name: tool.name,
    confirm: tool.confirm,
    confirmWhen: null,
    access: "changes",
    summary: null,
    paths: [],
    ids: [],
    alwaysAllowBy: null,
    untrustedOutput: true,
    liveData: false,
    opens: [],
    showsScreen: false,
  }));
}

/**
 * How many of a connection's tools the model may be given before the page
 * warns (proposed): the range of 30 to 50 tools past which a model picks its
 * tool less well, in Anthropic's tool search documentation (ADR-0111).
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
    case "connection_failed":
      return texts.connections.failures[error.failure];
    default:
      return texts.connections.refused.other;
  }
}

const LOOPBACK = new Set(["localhost", "127.0.0.1", "[::1]"]);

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

/** The name the window proposes for a server: its host. */
export function proposedName(address: string): string {
  return new URL(address).hostname;
}

/** What the window shows of a server before it is added. */
export interface Proposal {
  /** Who signs the user in: the authorization server's host, or no sign-in. */
  signIn: string;
  /** The rights it asks, joined, or « Non précisés ». */
  scopes: string;
  /** Jarvis cannot register with its authorization server. */
  unsupported: boolean;
}

export function proposal(metadata: ConnectionMetadata): Proposal {
  const authorization = metadata.authorization;
  if (authorization === null) {
    return { signIn: texts.connections.dialog.noSignIn, scopes: texts.connections.dialog.noScopes, unsupported: false };
  }
  return {
    signIn: issuerHost(authorization.issuer) ?? texts.connections.dialog.unknownSignIn,
    scopes: authorization.scopes.length > 0 ? authorization.scopes.join(", ") : texts.connections.dialog.noScopes,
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
