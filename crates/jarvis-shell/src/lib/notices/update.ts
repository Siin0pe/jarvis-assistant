// The update waiting to be installed, as the HUD points at it: a notice on
// the full screen, closed once per version, and a mark on the settings'
// gear. The core decides the update (ADR-0066); nothing here installs, a
// click sends `update.install`.

import { storedClosed } from "../closed";
import type { UpdateState } from "../protocol/UpdateState";

/** The version downloaded and waiting for a restart; `null` otherwise. */
export function readyVersion(update: UpdateState | null): string | null {
  return update?.phase === "ready" ? update.version : null;
}

/** The webview's storage key of the closed version. */
export const CLOSED_KEY = "jarvis.update.closed";

/** The version whose notice the user closed last. */
export const storedClosedVersion = storedClosed(CLOSED_KEY);

/** The version the notice shows: the one waiting, unless the user closed it. */
export function noticeVersion(update: UpdateState | null, closed: string | null): string | null {
  const version = readyVersion(update);
  return version !== null && version !== closed ? version : null;
}
