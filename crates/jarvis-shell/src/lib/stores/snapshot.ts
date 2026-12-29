// Rebuilds the HUD's state from a snapshot of the core: when the
// feed opens, and after it fell behind the bus. Like `apply`, it records
// what the core said and decides nothing.

import type { PermissionRequest } from "../protocol/PermissionRequest";
import type { Session } from "../protocol/Session";
import type { Turn } from "../protocol/Turn";
import type { TurnId } from "../protocol/TurnId";
import { addDelta, emptyAnswer, type Answer } from "./answer";
import { exchangesFromSession } from "./exchanges";
import type { HudState, ToolStep, TurnView } from "./hud";
import type { Snapshot } from "./source";

/**
 * Replaces in `state` what the snapshot carries: the listening state, the
 * model, the voice, the microphone's mode, the profile, the theme, the update, the settings, the
 * version that runs, the shortcuts, the notices, what comes next, whether
 * Jarvis speaks, the first-launch journey, and the turn shown (the running one, else the last
 * one of the open conversation). When events were lost (`missed > 0`), open
 * popups close as on `popup.closed` and the event-only maps (`plugins`,
 * `connections`, `modelsFolder`) clear so open screens read them again;
 * levels, telemetry and the view asked stay as they were until their next event.
 * The events that follow go on from the snapshot's `seq`: the ones it
 * already holds are skipped, and the events lost before it are counted in
 * `lostEvents`.
 */
export function reload(state: HudState, snapshot: Snapshot): void {
  const { status, session, tsMs } = snapshot;
  state.seq = snapshot.seq;
  state.lostEvents += snapshot.missed;
  if (snapshot.missed > 0) {
    state.reloaded = { missed: snapshot.missed, atMs: tsMs };
    for (const popup of state.popups) {
      if (popup.closedAtMs === null) popup.closedAtMs = tsMs;
    }
    state.plugins = {};
    state.connections = {};
    state.modelsFolder = null;
  }
  if (state.listen?.value !== status.listen) state.listen = { value: status.listen, sinceMs: tsMs };
  state.partial = null;
  state.voiceOutput = status.voiceOutput;
  state.voiceMode = status.voiceMode;
  state.profile = status.profile;
  state.model = status.model;
  state.modelRestarts += 1;
  state.theme = status.theme;
  state.voice = status.voice;
  state.update = status.update;
  state.models = status.models;
  state.settings = status.settings;
  state.version = status.version;
  state.shortcuts = status.shortcuts;
  state.onboarding = status.onboarding;
  state.notices = [...status.notices];
  state.upcoming = status.upcoming;
  state.weather = status.weather;
  if (state.speaking.value !== status.speaking) state.speaking = { value: status.speaking, sinceMs: tsMs };
  state.turn = turnShown(session, status.activeTurn, status.pendingRequests, tsMs);
  state.exchanges = exchangesFromSession(session);
  if (state.exchanges.length > 0 || state.turn !== null) state.lastActivityAtMs = tsMs;
}

function turnShown(
  session: Session | null,
  active: TurnId | null,
  cards: PermissionRequest[],
  tsMs: number,
): TurnView | null {
  const turns = session?.turns ?? [];
  const turn = active === null ? turns.at(-1) : turns.find((t) => t.id === active);
  if (turn === undefined) return null;
  const running = turn.id === active;
  // A card open belongs to the running turn: only one turn runs.
  const permission = running ? (cards.at(-1) ?? null) : null;
  const steps = stepsOf(turn);
  return {
    id: turn.id,
    input: turn.input,
    lang: turn.lang,
    text: turn.output,
    answer: answerOf(turn.output, tsMs),
    status: permission === null ? turn.status : "waiting_permission",
    working: false,
    // The history keeps no order between the text and the work: a card open
    // is work, then the answer's text, then any step.
    activity: permission !== null ? "work" : turn.output !== "" ? "text" : steps.length > 0 ? "work" : "none",
    // The core's history times its turns on the wall clock, not on the
    // bus's: the snapshot's time is the closest known on the HUD's.
    startedAtMs: tsMs,
    endedAtMs: running ? null : tsMs,
    latency: turn.latency,
    // A turn the snapshot reads has its first word in its latency, if any.
    firstWordMs: turn.latency?.firstWordMs ?? null,
    error: null,
    plan: permission?.plan ?? null,
    steps,
    permission,
    // A card the snapshot shows enters from the snapshot's time.
    permissionAtMs: permission === null ? null : tsMs,
    decision: null,
    decidedAtMs: null,
  };
}

/** The answer the snapshot holds, its words all known at the snapshot's time. */
function answerOf(text: string, tsMs: number): Answer {
  const answer = emptyAnswer();
  if (text !== "") addDelta(answer, text, tsMs);
  return answer;
}

function stepsOf(turn: Turn): ToolStep[] {
  return turn.toolCalls.map((call) => ({
    id: call.id,
    summary: call.summary ?? call.tool,
    label: call.label,
    pluginId: call.pluginId,
    readOnly: null,
    call,
    progress: null,
    result: turn.toolResults.find((r) => r.callId === call.id) ?? null,
    // The history keeps neither how long a call ran nor a card's answer: no
    // duration, and a call shows as its result says, in place.
    durationMs: null,
    shownAtMs: null,
    calledAtMs: null,
    endedAtMs: null,
  }));
}
