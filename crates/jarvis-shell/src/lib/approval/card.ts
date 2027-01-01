// What the approval card shows of a `permission.request`, and
// what its keys answer. The core decides what is asked, what « always »
// keeps (`always`) and which « oui » it takes by voice (`spokenYes`,
// ADR-0251); these functions only read it.

import type { ConnectionCard } from "../protocol/ConnectionCard";
import type { PermissionRequest } from "../protocol/PermissionRequest";
import { texts } from "../texts";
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
 * (ADR-0238), else `null`.
 */
export function connectionCard(request: PermissionRequest): ConnectionCard | null {
  const asked = askedCalls(request);
  if (asked.length !== 1) return null;
  return asked[0].connection ?? null;
}

/**
 * Whether Enter runs the calls. Only when the step is not risky: no call
 * with a guard of the core or an effect that asks by default or each time
 * (deletion, mail, a document edit, a formula, a protected folder), and no
 * text from outside behind it. A call asked only because the user set its
 * tool to « Demander » is not risky.
 */
export function enterRuns(request: PermissionRequest): boolean {
  return (
    request.plan.untrustedSources.length === 0 &&
    askedCalls(request).every(
      (call) =>
        call.reason === null &&
        call.effect.ask === "never" &&
        call.connection === null,
    )
  );
}

/** What the voice hint says: both answers, « non » only, or nothing. */
export type VoiceHint = "both" | "no" | null;

/**
 * The voice hint while the voice `listening`. The core takes a spoken
 * « non » always, and a spoken « oui » where the card says so (`spokenYes`,
 * ADR-0251).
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
