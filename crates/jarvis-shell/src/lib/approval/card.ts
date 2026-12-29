// What the approval card shows of a `permission.request`, and
// what its keys answer. The core decides what is asked, what « always »
// keeps (`always`) and which « oui » it takes by voice (`spokenYes`,
// ADR-0106); these functions only read it.

import type { CatalogueId } from "../protocol/CatalogueId";
import type { ConnectionCard } from "../protocol/ConnectionCard";
import type { PermissionRequest } from "../protocol/PermissionRequest";
import { texts } from "../texts";
import { CORE_PLUGIN } from "../tool-owner";
import type { PlannedCall } from "../protocol/PlannedCall";
import type { UserDecision } from "../protocol/UserDecision";

/** The calls the card asks about: those the user validates. */
export function askedCalls(request: PermissionRequest): PlannedCall[] {
  return request.plan.calls.filter((call) => call.needsValidation);
}

/** The sources of text from outside, each by its label in quotes: « Lire un mail », « Lire un fichier ». */
export function quoted(sources: string[]): string {
  return sources.map(texts.quoted).join(", ");
}

/** The question for one call: its summary as the tool writes it. */
export function question(call: PlannedCall): string {
  return `${call.call.summary ?? call.summary} ?`;
}

/**
 * The connection a search found, when a card asks about adding it alone
 * (ADR-0178), else `null`.
 */
export function connectionCard(request: PermissionRequest): ConnectionCard | null {
  const asked = askedCalls(request);
  if (asked.length !== 1) return null;
  return asked[0].connection ?? null;
}

/**
 * The account the card offers to link, or `null` for any other step: the
 * core's `connections.link` alone on the card (ADR-0134), whose buttons then
 * say what they do.
 */
export function linkedAccount(request: PermissionRequest): CatalogueId | null {
  const asked = askedCalls(request);
  if (asked.length !== 1) return null;
  const { pluginId, tool, arguments: given } = asked[0].call;
  if (pluginId !== CORE_PLUGIN || tool !== "connections.link") return null;
  if (given === null || typeof given !== "object" || !("account" in given)) return null;
  switch (given.account) {
    case "gmail":
    case "google_calendar":
    case "google_drive":
    case "google_sheets":
    case "google_docs":
    case "google_slides":
      return given.account;
    default:
      return null;
  }
}

/**
 * Whether Enter runs the calls. Only when the step is not risky: no call
 * with a reason of the spec to confirm (deletion, system command, mail,
 * invitation, a document edit, protected folder) and no text from outside
 * behind it. A call asked only because the user set its tool to
 * « Demander » is not risky.
 */
export function enterRuns(request: PermissionRequest): boolean {
  return (
    request.plan.untrustedSources.length === 0 &&
    askedCalls(request).every((call) => call.reason === null && call.connection === null)
  );
}

/** What the voice hint says: both answers, « non » only, or nothing. */
export type VoiceHint = "both" | "no" | null;

/**
 * The voice hint while the voice `listening`. The core takes a spoken
 * « non » always, and a spoken « oui » where the card says so (`spokenYes`,
 * ADR-0106).
 */
export function voiceHint(request: PermissionRequest, listening: boolean): VoiceHint {
  if (!listening) return null;
  return request.spokenYes ? "both" : "no";
}

/** The answer a key gives on the card, or `null` for a key it leaves alone. */
export function keyAnswer(key: string, request: PermissionRequest): UserDecision | null {
  if (key === "Escape") return "deny";
  if (key === "Enter" && enterRuns(request)) return "allow_once";
  return null;
}

/** How long the card takes to come in (`--duration-enter`). */
export const ENTER_MS = 400;

/** How long the card takes to leave once answered. */
export const LEAVE_MS = 250;

/**
 * Where an animation of `durationMs` started at `fromMs` stands at `nowMs`,
 * from 0 to 1, eased like the mockup's `cubic-bezier(.2,.7,.2,1)` (an
 * ease-out; a cubic approximation is close enough for 0.4 s).
 */
export function progress(nowMs: number, fromMs: number, durationMs: number): number {
  const linear = Math.min(1, Math.max(0, (nowMs - fromMs) / durationMs));
  return 1 - (1 - linear) ** 3;
}
