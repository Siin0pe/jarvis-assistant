// The first journey's commands and what the HUD says of the core's answers.
// It decides nothing: a typed « oui » or « non » goes to the core
// as any request, and the core answers the open card with it (`turn.submit`).

import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";
import type { ModelHealth } from "../protocol/ModelHealth";
import type { UserDecision } from "../protocol/UserDecision";
import type { TurnView } from "../stores/hud";
import { journeyTexts, refusalTexts } from "../texts";

/** The request typed, or `null` when there is nothing to send. */
export function submitCommand(text: string): Command | null {
  const trimmed = text.trim();
  return trimmed === "" ? null : { type: "turn.submit", text: trimmed };
}

/** `turn.interrupt` for the turn shown, while it runs or waits on a card. */
export function interruptCommand(turn: TurnView | null): Command | null {
  if (turn?.id == null) return null;
  if (turn.status !== "running" && turn.status !== "waiting_permission") return null;
  return { type: "turn.interrupt", turnId: turn.id };
}

/** The answer to the card the turn waits on, given with its buttons. */
export function decideCommand(turn: TurnView | null, decision: UserDecision): Command | null {
  const card = turn?.permission;
  if (card == null) return null;
  return { type: "permission.decide", planId: card.plan.id, decision, rejected: [] };
}

/** What the HUD says of the core's answer to a command; `null` when it went through. */
export function refusal(outcome: CommandOutcome): string | null {
  if (outcome.status !== "rejected") return null;
  const { error } = outcome;
  switch (error.code) {
    case "model_unavailable":
    case "update_installing":
    case "unknown_turn":
    case "unknown_plan":
      return refusalTexts[error.code];
    // The core's reason, in the user's language: a « oui » that answers no
    // card, for example.
    case "invalid_argument":
      return `${refusalTexts.invalid} ${error.reason}`;
    default:
      return `${refusalTexts.other} ${error.code}`;
  }
}

/** A sentence when the model cannot answer yet, so a refusal is never a surprise. */
export function modelNotice(model: ModelHealth | null): string | null {
  switch (model?.state) {
    case "starting":
    case "downloading":
      return journeyTexts.modelStarting;
    case "stopped":
    case "down":
      return journeyTexts.modelDown;
    default:
      return null;
  }
}
