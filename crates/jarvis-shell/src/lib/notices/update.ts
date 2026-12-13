// The update waiting to be installed, as the HUD points at it: a notice on
// the full screen, closed once per version, and a mark on the settings'
// gear. The core decides the update (ADR-0066); nothing here installs, a
// click sends `update.install`.

import type { UpdateState } from "../protocol/UpdateState";

/** The version downloaded and waiting for a restart; `null` otherwise. */
export function readyVersion(update: UpdateState | null): string | null {
  return update?.phase === "ready" ? update.version : null;
}

/** Where the HUD keeps the version whose notice the user closed. */
export interface ClosedVersion {
  /** The version closed last; `null` when none, or when it cannot be read. */
  read(): string | null;
  /** Keeps `version` as closed. */
  write(version: string): void;
}

/** The webview's storage key of the closed version. */
export const CLOSED_KEY = "jarvis.update.closed";

/**
 * The closed version in the webview's storage, kept across restarts. A
 * storage that refuses (private mode, quota) keeps nothing: the notice
 * comes back at the next start, never the other way round.
 */
export const storedClosedVersion: ClosedVersion = {
  read() {
    try {
      return globalThis.localStorage?.getItem(CLOSED_KEY) ?? null;
    } catch (e: unknown) {
      console.warn("the closed update notice could not be read", e);
      return null;
    }
  },
  write(version) {
    try {
      globalThis.localStorage?.setItem(CLOSED_KEY, version);
    } catch (e: unknown) {
      console.warn("the closed update notice could not be kept", e);
    }
  },
};

/** The version the notice shows: the one waiting, unless the user closed it. */
export function noticeVersion(update: UpdateState | null, closed: string | null): string | null {
  const version = readyVersion(update);
  return version !== null && version !== closed ? version : null;
}
