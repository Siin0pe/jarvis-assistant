// Applies the core's events to the HUD's state, in the order they arrive
// (`state.ts` keeps the types and the empty state). `apply` changes the state
// in place, so a Svelte `$state` proxy tracks each field without the state
// being copied at every event.

import type { Lang } from "../protocol/Lang";
import type { Event } from "../protocol/Event";
import type { EventEnvelope } from "../protocol/EventEnvelope";
import type { ToolCallId } from "../protocol/ToolCallId";
import type { TurnId } from "../protocol/TurnId";
import type { UserInput } from "../protocol/UserInput";
import { addDelta, emptyAnswer, free, reach } from "./answer";
import { exchangeRequest, recordExchange } from "./exchanges";
import {
  HISTORY_MS,
  POPUPS_KEPT,
  RECENT_EXCHANGES_KEPT,
  type HudState,
  type ToolStep,
  type TurnView,
} from "./state";

/**
 * Applies one event to `state`. An event whose `seq` is not past the last
 * one applied is a repeat and is ignored; a turn's event that names another
 * turn than the one shown is late and is ignored too.
 */
export function apply(state: HudState, envelope: EventEnvelope): void {
  if (state.seq !== null) {
    if (envelope.seq <= state.seq) return;
    state.lostEvents += envelope.seq - state.seq - 1;
  }
  state.seq = envelope.seq;
  const at = envelope.tsMs;
  const event = envelope.event;
  switch (event.type) {
    case "turn.started":
      state.partial = null;
      state.turn = newTurn(envelope.turnId, event.input, event.lang, at, state.voiceOutput === true);
      state.lastActivityAtMs = at;
      return;
    case "listen.state":
      state.partial = null;
      state.listen = { value: event.state, sinceMs: at };
      return;
    case "listen.woke":
      state.woke = { value: event.source, sinceMs: at };
      return;
    case "listen.partial":
      state.partial = event.text === "" ? null : event.text;
      return;
    case "speech.state":
      state.speechTurn = envelope.turnId;
      if (state.speaking.value !== event.speaking) {
        state.speaking = { value: event.speaking, sinceMs: at };
      }
      if (!event.speaking) {
        state.lastActivityAtMs = at;
      }
      // The voice is done with the turn, or was stopped: the rest shows.
      if (!event.speaking && state.turn !== null && envelope.turnId === state.turn.id) {
        free(state.turn.answer, at);
      }
      return;
    case "voice.level":
      // In place: up to 30 a second, and only the readers of a field that
      // changed run again.
      state.levels.input = event.input;
      state.levels.output = event.output;
      state.levels.atMs = at;
      return;
    case "telemetry.tick": {
      const { type: _type, ...telemetry } = event;
      state.telemetry = telemetry;
      const { cpuPercent, gpuPercent, tokensPerSecond } = event;
      state.history = [
        ...state.history.filter((reading) => at - reading.atMs < HISTORY_MS),
        { atMs: at, cpuPercent, gpuPercent, tokensPerSecond },
      ];
      return;
    }
    case "notice":
      state.notices = state.notices.filter((n) => n.id !== event.notice.id);
      state.notices.push(event.notice);
      return;
    case "notice.closed":
      state.notices = state.notices.filter((n) => n.id !== event.id);
      return;
    case "upcoming.changed":
      state.upcoming = event.next;
      return;
    case "weather.changed":
      state.weather = event.reading;
      return;
    case "session.changed":
      state.exchanges = event.exchanges.slice(-RECENT_EXCHANGES_KEPT);
      if (state.exchanges.length > 0) state.lastActivityAtMs = at;
      return;
    case "model.health":
      state.model = event.health;
      if (event.health.state !== "ready" && event.health.state !== "degraded") state.modelRestarts += 1;
      return;
    case "voice.health":
      state.voice = event.health;
      return;
    case "plugin.state":
      state.plugins[event.pluginId] = event.state;
      return;
    case "connection.state":
      state.connections[event.connectionId] = event.state;
      return;
    case "connection.removed":
      state.connections[event.connectionId] = null;
      return;
    case "profile.changed":
      state.profile = event.profile;
      return;
    case "theme.changed":
      state.theme = event.theme;
      return;
    case "settings.changed":
      state.settings = event.settings;
      return;
    case "update.state":
      state.update = event.state;
      return;
    case "onboarding.state":
      state.onboarding = event.state;
      return;
    case "voice.output":
      state.voiceOutput = event.enabled;
      if (!event.enabled && state.turn !== null) free(state.turn.answer, at);
      return;
    case "voice.mode":
      state.voiceMode = event.mode;
      return;
    case "ui.show":
      state.view = { value: event.view, sinceMs: at };
      return;
    case "shortcuts.state":
      state.shortcuts = event.shortcuts;
      return;
    case "models.state":
      state.models = event.install;
      return;
    case "modelsFolder.state":
      state.modelsFolder = event.state;
      return;
    case "popup.shown":
      state.popups.push({
        id: event.popupId,
        pluginId: event.pluginId,
        surface: event.surface,
        privacy: event.privacy,
        shownAtMs: at,
        closedAtMs: null,
      });
      if (state.popups.length > POPUPS_KEPT) {
        state.popups = state.popups.slice(state.popups.length - POPUPS_KEPT);
      }
      return;
    case "popup.closed": {
      // The close is idempotent: a popup already closed keeps its first time.
      for (let i = state.popups.length - 1; i >= 0; i--) {
        const popup = state.popups[i];
        if (popup?.id === event.popupId && popup.closedAtMs === null) {
          popup.closedAtMs = at;
          return;
        }
      }
      return;
    }
    default:
      applyToTurn(state.turn, envelope.turnId, event, at);
      if (event.type === "turn.ended") {
        freeAtEnd(state, envelope.turnId, at);
        recordEndedTurn(state, envelope.turnId, at);
      }
  }
}

/**
 * Records a finished turn that answered something into `state.exchanges`,
 * deduplicated by `turnId`, and resets the recent exchanges' idle clock.
 */
function recordEndedTurn(state: HudState, turnId: TurnId | null, at: number): void {
  const turn = state.turn;
  if (turn === null || turnId === null || turnId !== turn.id) return;
  state.lastActivityAtMs = at;
  if (turn.text.trim() === "") return;
  state.exchanges = recordExchange(state.exchanges, {
    turnId,
    request: exchangeRequest(turn.input),
    answer: turn.text,
    lang: turn.lang,
  });
}

/**
 * A turn stopped or failed shows all it received. A turn done keeps
 * waiting for the voice, which often starts a short answer after its end:
 * `speech.state` off shows the rest, and the core sends `speech.sentence`
 * with no end when the voice reads none of it.
 */
function freeAtEnd(state: HudState, turnId: TurnId | null, at: number): void {
  const turn = state.turn;
  if (turn === null || turnId !== turn.id) return;
  if (turn.status !== "done") free(turn.answer, at);
}

function newTurn(id: TurnId | null, input: UserInput, lang: Lang, at: number, voiced: boolean): TurnView {
  return {
    id,
    input,
    lang,
    text: "",
    answer: emptyAnswer(voiced),
    status: "running",
    working: false,
    activity: "none",
    startedAtMs: at,
    endedAtMs: null,
    latency: null,
    firstWordMs: null,
    error: null,
    plan: null,
    steps: [],
    permission: null,
    permissionAtMs: null,
    decision: null,
    decidedAtMs: null,
  };
}

/** The events that belong to the turn shown. */
type TurnEvent = Extract<
  Event,
  {
    type:
      | "turn.delta"
      | "turn.working"
      | "turn.first_word"
      | "speech.sentence"
      | "tool.plan"
      | "tool.call"
      | "tool.progress"
      | "tool.result"
      | "permission.request"
      | "permission.decision"
      | "turn.ended";
  }
>;

function applyToTurn(turn: TurnView | null, turnId: TurnId | null, event: TurnEvent, at: number): void {
  if (turn === null || turnId !== turn.id) return;
  if (event.type === "turn.delta") turn.activity = "text";
  else if (WORK.has(event.type)) turn.activity = "work";
  switch (event.type) {
    case "turn.delta":
      turn.text += event.text;
      addDelta(turn.answer, event.text, at);
      turn.working = false;
      return;
    case "turn.working":
      turn.working = true;
      return;
    case "turn.first_word":
      turn.firstWordMs = event.afterMs;
      return;
    case "speech.sentence":
      if (event.end === null) free(turn.answer, at);
      else reach(turn.answer, event.end, at);
      return;
    case "tool.plan":
      turn.plan = event.plan;
      for (const planned of event.plan.calls) {
        const step = stepOf(turn, planned.call.id, planned.summary, at);
        step.label = planned.call.label;
        step.pluginId = planned.call.pluginId;
        step.readOnly = planned.readOnly;
      }
      return;
    case "tool.call": {
      const step = stepOf(turn, event.call.id, event.call.summary ?? event.call.tool, at);
      step.call = event.call;
      step.label = event.call.label;
      step.pluginId = event.call.pluginId;
      step.calledAtMs = at;
      return;
    }
    case "tool.progress": {
      const { type: _type, callId, ...progress } = event;
      const step = turn.steps.find((s) => s.id === callId);
      if (step) step.progress = progress;
      return;
    }
    case "tool.result": {
      const { callId, receipt } = event.result;
      // A call refused before any plan has no step yet: its receipt makes one,
      // as a snapshot would show it.
      const step =
        turn.steps.find((s) => s.id === callId) ??
        (receipt === undefined ? undefined : stepOf(turn, callId, receipt, at));
      if (step) {
        step.result = event.result;
        step.durationMs = event.durationMs;
        step.endedAtMs = at;
      }
      return;
    }
    case "permission.request":
      turn.permission = event.request;
      turn.permissionAtMs = at;
      turn.status = "waiting_permission";
      // The turn now waits for the user, not for the model.
      turn.working = false;
      return;
    case "permission.decision":
      if (turn.permission?.plan.id === event.planId) {
        turn.permission = null;
        turn.decision = event.decision;
        turn.decidedAtMs = at;
        turn.status = "running";
      }
      return;
    case "turn.ended":
      turn.status = event.status;
      turn.latency = event.latency;
      turn.firstWordMs = event.latency.firstWordMs ?? turn.firstWordMs;
      turn.error = event.error;
      turn.endedAtMs = at;
      turn.working = false;
      turn.permission = null;
      return;
  }
}

/** The events of a step of work, as opposed to answer text. */
const WORK: ReadonlySet<TurnEvent["type"]> = new Set([
  "turn.working",
  "tool.plan",
  "tool.call",
  "tool.progress",
  "tool.result",
]);

function stepOf(turn: TurnView, id: ToolCallId, summary: string, at: number): ToolStep {
  let step = turn.steps.find((s) => s.id === id);
  if (!step) {
    step = {
      id,
      summary,
      pluginId: null,
      readOnly: null,
      call: null,
      progress: null,
      result: null,
      durationMs: null,
      shownAtMs: at,
      calledAtMs: null,
      endedAtMs: null,
    };
    turn.steps.push(step);
  }
  return step;
}
