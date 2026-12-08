// What the HUD shows, kept from the core's events. One state for every
// screen; it only records what the core said, it decides nothing (ADR-0005).
// `apply` changes the state in place, so a Svelte `$state` proxy tracks
// each field without the state being copied at every event.

import type { CoreSettings } from "../protocol/CoreSettings";
import type { Event } from "../protocol/Event";
import type { EventEnvelope } from "../protocol/EventEnvelope";
import type { HudView } from "../protocol/HudView";
import type { LatencyStats } from "../protocol/LatencyStats";
import type { ListenState } from "../protocol/ListenState";
import type { ModelHealth } from "../protocol/ModelHealth";
import type { ModelInstall } from "../protocol/ModelInstall";
import type { ModelProfileId } from "../protocol/ModelProfileId";
import type { Notice } from "../protocol/Notice";
import type { PermissionRequest } from "../protocol/PermissionRequest";
import type { PluginId } from "../protocol/PluginId";
import type { PluginState } from "../protocol/PluginState";
import type { ShortcutStatus } from "../protocol/ShortcutStatus";
import type { Theme } from "../protocol/Theme";
import type { ToolCall } from "../protocol/ToolCall";
import type { ToolCallId } from "../protocol/ToolCallId";
import type { ToolPlan } from "../protocol/ToolPlan";
import type { ToolResult } from "../protocol/ToolResult";
import type { TurnId } from "../protocol/TurnId";
import type { TurnStatus } from "../protocol/TurnStatus";
import type { UpdateState } from "../protocol/UpdateState";
import type { UserDecision } from "../protocol/UserDecision";
import type { UserInput } from "../protocol/UserInput";
import type { VoiceHealth } from "../protocol/VoiceHealth";
import type { WakeSource } from "../protocol/WakeSource";
import { addDelta, emptyAnswer, type Answer } from "./answer";

/** The fields of one event type, without its tag. */
type Payload<T extends Event["type"]> = Omit<Extract<Event, { type: T }>, "type">;

/** The last `telemetry.tick`. */
export type Telemetry = Payload<"telemetry.tick">;

/** The span the indicators' curves draw (JAR-195), in milliseconds. */
export const HISTORY_MS = 60_000;

/** What the curves draw of one tick, at its `tsMs`. */
export type Reading = { atMs: number } & Pick<Telemetry, "cpuPercent" | "gpuPercent" | "tokensPerSecond">;

/** The last `tool.progress` of a call. */
export type ToolProgress = Omit<Payload<"tool.progress">, "callId">;

/** One step of a turn: a call announced by its plan, run, then answered. */
export interface ToolStep {
  /** The call's id. */
  id: ToolCallId;
  /** What it does, in the user's words. */
  summary: string;
  /** The call once it runs; `null` while it is only planned. */
  call: ToolCall | null;
  /** Its last progress report. */
  progress: ToolProgress | null;
  /** Its result, once it ended. */
  result: ToolResult | null;
  /** `tsMs` of its `tool.call`. */
  startedAtMs: number | null;
  /** `tsMs` of its `tool.result`. */
  endedAtMs: number | null;
  /** The user refused it on its card (`permission.decision`). */
  refused: boolean;
}

/** The turn shown: the running one, or the last one ended. */
export interface TurnView {
  /** Its id, from the envelope. */
  id: TurnId | null;
  /** What the user asked. */
  input: UserInput;
  /** The answer so far. */
  text: string;
  /** The same answer as words, each with the time it arrived. */
  answer: Answer;
  /** Running, waiting for the user, or how it ended. */
  status: TurnStatus;
  /** `turn.working` seen and no answer text since. */
  working: boolean;
  /**
   * What it did last: answer text (`turn.delta`), or a step of work
   * (`turn.working`, a plan, a tool's call, progress or result). The voice
   * stays on from a turn's first sound to its last (`speech.state`), tools
   * included, so this tells a turn that speaks from one that works.
   */
  activity: "none" | "text" | "work";
  /** `tsMs` of `turn.started`. */
  startedAtMs: number;
  /** `tsMs` of `turn.ended`. */
  endedAtMs: number | null;
  /** Latency measures, once ended. */
  latency: LatencyStats | null;
  /**
   * The first word heard, in milliseconds from the end of the request, as
   * the core measured it (`turn.first_word`, or `turn.ended`'s latency).
   */
  firstWordMs: number | null;
  /** What went wrong, when it failed. */
  error: string | null;
  /** The last plan announced. */
  plan: ToolPlan | null;
  /** Its calls, in the plan's order, then any call outside a plan. */
  steps: ToolStep[];
  /** The card waiting for the user's answer. */
  permission: PermissionRequest | null;
  /** `tsMs` of the last `permission.request`, for the card's entrance. */
  permissionAtMs: number | null;
  /** The user's answer to the last card. */
  decision: UserDecision | null;
  /** `tsMs` of the last card's answer, for its exit. */
  decidedAtMs: number | null;
}

/** A boolean state and when it last changed, for animations. */
export interface Since<T> {
  /** The value. */
  value: T;
  /** `tsMs` of the event that set it. */
  sinceMs: number;
}

/** Everything the HUD shows. */
export interface HudState {
  /** `seq` of the last event applied, `null` before the first event of a stream. */
  seq: number | null;
  /** Events missed: the sum of the gaps between `seq` values, and the events a snapshot replaced. */
  lostEvents: number;
  /** The last snapshot that replaced lost events (JAR-137); `null` while none was lost. */
  reloaded: { missed: number; atMs: number } | null;
  /** Listening state. */
  listen: Since<ListenState> | null;
  /**
   * The last wake (`listen.woke`): the wake word or the shortcut. Sent at
   * every wake, also in a conversation already listening, so the orb and
   * the core show at once that Jarvis heard its name (JAR-183).
   */
  woke: Since<WakeSource> | null;
  /** Whether Jarvis's voice plays. */
  speaking: Since<boolean>;
  /**
   * The turn whose words Jarvis says, from `speech.state`'s envelope: not
   * always the turn shown (« répète », a spoken notice).
   */
  speechTurn: TurnId | null;
  /** Sound levels, 0 to 100. */
  levels: { input: number; output: number; atMs: number };
  /** The turn shown. */
  turn: TurnView | null;
  /** Notices open, oldest first. */
  notices: Notice[];
  /** The last telemetry tick. */
  telemetry: Telemetry | null;
  /**
   * The ticks of the last `HISTORY_MS`, oldest first, for the indicators'
   * curves: at most one a second, so 60. No tick comes while the HUD is
   * hidden, which leaves a hole in the curves.
   */
  history: Reading[];
  /** Model server state. */
  model: ModelHealth | null;
  /** Voice chain state. */
  voice: VoiceHealth | null;
  /** Plugin states, by id. */
  plugins: Record<PluginId, PluginState>;
  /** Model profile in use. */
  profile: ModelProfileId | null;
  /** Theme in use: a plugin's colors or Jarvis's, dark or light. */
  theme: Theme | null;
  /** Settings last published. */
  settings: CoreSettings | null;
  /** Update state. */
  update: UpdateState | null;
  /** `false` when answers are text only. */
  voiceOutput: boolean | null;
  /** View the core asked to open last. */
  view: Since<HudView> | null;
  /** Global shortcuts. */
  shortcuts: ShortcutStatus[] | null;
  /** The models' installation, for the first start screen (JAR-37). */
  models: ModelInstall | null;
}

/** Whether `turn` is still going: answering, or waiting for the user's card. */
export function isRunning(turn: TurnView | null): turn is TurnView {
  return turn?.status === "running" || turn?.status === "waiting_permission";
}

/** The state before any event. */
export function initialState(): HudState {
  return {
    seq: null,
    lostEvents: 0,
    reloaded: null,
    listen: null,
    woke: null,
    speaking: { value: false, sinceMs: 0 },
    speechTurn: null,
    levels: { input: 0, output: 0, atMs: 0 },
    turn: null,
    notices: [],
    telemetry: null,
    history: [],
    model: null,
    voice: null,
    plugins: {},
    profile: null,
    theme: null,
    settings: null,
    update: null,
    voiceOutput: null,
    view: null,
    shortcuts: null,
    models: null,
  };
}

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
      state.turn = newTurn(envelope.turnId, event.input, at);
      return;
    case "listen.state":
      state.listen = { value: event.state, sinceMs: at };
      return;
    case "listen.woke":
      state.woke = { value: event.source, sinceMs: at };
      return;
    case "speech.state":
      state.speechTurn = envelope.turnId;
      if (state.speaking.value !== event.speaking) {
        state.speaking = { value: event.speaking, sinceMs: at };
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
    case "model.health":
      state.model = event.health;
      return;
    case "voice.health":
      state.voice = event.health;
      return;
    case "plugin.state":
      state.plugins[event.pluginId] = event.state;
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
    case "voice.output":
      state.voiceOutput = event.enabled;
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
    default:
      applyToTurn(state.turn, envelope.turnId, event, at);
  }
}

function newTurn(id: TurnId | null, input: UserInput, at: number): TurnView {
  return {
    id,
    input,
    text: "",
    answer: emptyAnswer(),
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
    case "tool.plan":
      turn.plan = event.plan;
      for (const planned of event.plan.calls) stepOf(turn, planned.call.id, planned.summary);
      return;
    case "tool.call": {
      const step = stepOf(turn, event.call.id, event.call.summary ?? event.call.tool);
      step.call = event.call;
      step.startedAtMs = at;
      return;
    }
    case "tool.progress": {
      const { type: _type, callId, ...progress } = event;
      const step = turn.steps.find((s) => s.id === callId);
      if (step) step.progress = progress;
      return;
    }
    case "tool.result": {
      const step = turn.steps.find((s) => s.id === event.result.callId);
      if (step) {
        step.result = event.result;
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
        // « non » refuses every call of the plan, as the core's gate does
        // (`PermissionGate::verdicts`); otherwise only those refused one by
        // one. Until JAR-172 says so in the `tool.result` itself.
        for (const planned of turn.permission.plan.calls) {
          const refused = event.decision === "deny" || event.rejected.includes(planned.call.id);
          const step = turn.steps.find((s) => s.id === planned.call.id);
          if (step && refused) step.refused = true;
        }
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

function stepOf(turn: TurnView, id: ToolCallId, summary: string): ToolStep {
  let step = turn.steps.find((s) => s.id === id);
  if (!step) {
    step = { id, summary, call: null, progress: null, result: null, startedAtMs: null, endedAtMs: null, refused: false };
    turn.steps.push(step);
  }
  return step;
}
