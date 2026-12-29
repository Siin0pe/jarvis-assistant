// What the HUD shows, as the store keeps it: one state for every screen,
// holding only what the core said (ADR-0005). This module is the leaf of the
// store: the types and the state before any event; `apply.ts` changes it.

import type { Answer } from "./answer";
import type { ConnectionId } from "../protocol/ConnectionId";
import type { ConnectionState } from "../protocol/ConnectionState";
import type { CoreSettings } from "../protocol/CoreSettings";
import type { Event } from "../protocol/Event";
import type { Exchange } from "../protocol/Exchange";
import type { HudView } from "../protocol/HudView";
import type { LatencyStats } from "../protocol/LatencyStats";
import type { Lang } from "../protocol/Lang";
import type { ListenState } from "../protocol/ListenState";
import type { ModelHealth } from "../protocol/ModelHealth";
import type { ModelInstall } from "../protocol/ModelInstall";
import type { ModelsFolderState } from "../protocol/ModelsFolderState";
import type { ModelProfileId } from "../protocol/ModelProfileId";
import type { Notice } from "../protocol/Notice";
import type { OnboardingState } from "../protocol/OnboardingState";
import type { PermissionRequest } from "../protocol/PermissionRequest";
import type { PluginId } from "../protocol/PluginId";
import type { PluginState } from "../protocol/PluginState";
import type { PopupId } from "../protocol/PopupId";
import type { PopupSurface } from "../protocol/PopupSurface";
import type { PrivacyNote } from "../protocol/PrivacyNote";
import type { ShortcutStatus } from "../protocol/ShortcutStatus";
import type { Theme } from "../protocol/Theme";
import type { ToolCall } from "../protocol/ToolCall";
import type { ToolCallId } from "../protocol/ToolCallId";
import type { ToolLabel } from "../protocol/ToolLabel";
import type { ToolPlan } from "../protocol/ToolPlan";
import type { ToolResult } from "../protocol/ToolResult";
import type { TurnId } from "../protocol/TurnId";
import type { TurnStatus } from "../protocol/TurnStatus";
import type { UpcomingItem } from "../protocol/UpcomingItem";
import type { WeatherReading } from "../protocol/WeatherReading";
import type { UpdateState } from "../protocol/UpdateState";
import type { UserDecision } from "../protocol/UserDecision";
import type { UserInput } from "../protocol/UserInput";
import type { VoiceHealth } from "../protocol/VoiceHealth";
import type { VoiceMode } from "../protocol/VoiceMode";
import type { WakeSource } from "../protocol/WakeSource";

/** The fields of one event type, without its tag. */
type Payload<T extends Event["type"]> = Omit<Extract<Event, { type: T }>, "type">;

/** The last `telemetry.tick`. */
export type Telemetry = Payload<"telemetry.tick">;

/** The span the indicators' curves draw, in milliseconds. */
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
  /** The tool's label, in each language, when it declares one. */
  label?: ToolLabel;
  /** The plugin whose tool it is, from its plan or its call; `null` for a call refused before any plan. */
  pluginId: PluginId | null;
  /** Whether it changes nothing, as its plan said; `null` for a call with no plan, and for a step a snapshot holds. */
  readOnly: boolean | null;
  /** The call once it runs; `null` while it is only planned. */
  call: ToolCall | null;
  /** Its last progress report. */
  progress: ToolProgress | null;
  /** Its result, once it ended. */
  result: ToolResult | null;
  /**
   * How long its tool ran, in ms, as its `tool.result` says: timed by the
   * core around the call, never from the events' `tsMs`, which a call and
   * its result may share. `null` until it ends, and for a call that never
   * ran.
   */
  durationMs: number | null;
  /**
   * `tsMs` of the first event that named it (its plan or its call), for its
   * entrance; `null` for a step a snapshot holds, drawn in place.
   */
  shownAtMs: number | null;
  /** `tsMs` of its `tool.call`; `null` until it runs, and for a step a snapshot holds. */
  calledAtMs: number | null;
  /** `tsMs` of its `tool.result`; `null` until it ends, and for a step a snapshot holds. */
  endedAtMs: number | null;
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
   * included but for a card's question, so this tells a turn that speaks from one that works.
   */
  activity: "none" | "text" | "work";
  /** The language of the answer and of the core's words in the turn (`Turn.lang`). */
  lang: Lang;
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

/**
 * A popup a plugin showed (ADR-0067): its typed surface, the
 * privacy note the HUD words, and when the core opened and closed it.
 */
export interface PopupView {
  /** The core's id, what `popup.close` names. */
  id: PopupId;
  /** The plugin that showed it, whose tools its buttons run. */
  pluginId: PluginId;
  /** What to draw, already typed and checked by the core. */
  surface: PopupSurface;
  /** What the HUD says left the computer, from the closed list. */
  privacy: PrivacyNote;
  /** `tsMs` of its `popup.shown`, for its entry. */
  shownAtMs: number;
  /** `tsMs` of its `popup.closed`; `null` while it is open. */
  closedAtMs: number | null;
}

/** The popups the HUD keeps. The core opens at most 64 (ADR-0067), so the
 * HUD holds no more than that: a closed popup stays until its leave has
 * been drawn, and the oldest goes when a new one would pass the bound.
 */
export const POPUPS_KEPT = 64;

/**
 * Most recent answered exchanges shown on the right of the full screen
 * (proposed: LangChain's `ConversationBufferWindowMemory` default `k = 5`).
 */
export const RECENT_EXCHANGES_MAX = 5;

/**
 * Answered exchanges kept in the store: one past `RECENT_EXCHANGES_MAX` so
 * excluding the finished turn still shown at the bottom leaves 5 exchanges.
 */
export const RECENT_EXCHANGES_KEPT = RECENT_EXCHANGES_MAX + 1;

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
  /** The last snapshot that replaced lost events; `null` while none was lost. */
  reloaded: { missed: number; atMs: number } | null;
  /** Listening state. */
  listen: Since<ListenState> | null;
  /** The partial text of the request being spoken (`listen.partial`); `null` when none. */
  partial: string | null;
  /**
   * The last wake (`listen.woke`): the wake word or the shortcut. Sent at
   * every wake, also in a conversation already listening, so the orb and
   * the core show at once that Jarvis heard its name.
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
  /**
   * Answered exchanges of the open conversation, oldest first: loaded from a
   * snapshot, extended on `turn.ended` (by `turnId`), and replaced whole on
   * `session.changed`. Kept to `RECENT_EXCHANGES_KEPT` so excluding the turn
   * shown at the bottom still leaves `RECENT_EXCHANGES_MAX`.
   */
  exchanges: Exchange[];
  /**
   * `tsMs` of the last turn start, turn end, voice end, or loaded session
   * exchanges, for the recent exchanges' 1-minute fade timer; `null` before any.
   */
  lastActivityAtMs: number | null;
  /** Notices open, oldest first. */
  notices: Notice[];
  /** What comes next (`upcoming.changed`); `null` when nothing is to come. */
  upcoming: UpcomingItem | null;
  /** The latest weather (`weather.changed`); `null` when there is none. */
  weather: WeatherReading | null;
  /** The popups a plugin showed, oldest first, closed ones until their leave ends. */
  popups: PopupView[];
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
  /**
   * How many times the model server may have stopped or started: each
   * `model.health` that says so (`degraded` does not: the same server can
   * answer again), and each snapshot, whose lost events may have. A screen waiting for a restart compares it, since a batch of events
   * can go through `starting` and back to `ready` before any effect runs.
   */
  modelRestarts: number;
  /** Voice chain state. */
  voice: VoiceHealth | null;
  /** Plugin states, by id. */
  plugins: Record<PluginId, PluginState>;
  /**
   * Connection states, by id, from `connection.state`; `null` once
   * `connection.removed` said it is gone.
   */
  connections: Record<ConnectionId, ConnectionState | null>;
  /** Model profile in use. */
  profile: ModelProfileId | null;
  /** Theme in use: a plugin's colors or Jarvis's, dark or light. */
  theme: Theme | null;
  /** Settings last published. */
  settings: CoreSettings | null;
  /** Version of Jarvis that runs, from the first snapshot (`CoreStatus.version`). */
  version: string | null;
  /** Update state. */
  update: UpdateState | null;
  /** `false` when answers are text only. */
  voiceOutput: boolean | null;
  /** The microphone's mode, whether or not push to talk is held. */
  voiceMode: VoiceMode | null;
  /** View the core asked to open last. */
  view: Since<HudView> | null;
  /** Global shortcuts. */
  shortcuts: ShortcutStatus[] | null;
  /** The models' installation, for the first start screen. */
  models: ModelInstall | null;
  /** The models folder and its move (`modelsFolder.state`), if known. */
  modelsFolder: ModelsFolderState | null;
  /**
   * The first-launch journey (`onboarding.state`); `null` until the
   * core says where it stands.
   */
  onboarding: OnboardingState | null;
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
    partial: null,
    woke: null,
    speaking: { value: false, sinceMs: 0 },
    speechTurn: null,
    levels: { input: 0, output: 0, atMs: 0 },
    turn: null,
    exchanges: [],
    lastActivityAtMs: null,
    notices: [],
    upcoming: null,
    weather: null,
    popups: [],
    telemetry: null,
    history: [],
    model: null,
    modelRestarts: 0,
    voice: null,
    plugins: {},
    connections: {},
    profile: null,
    theme: null,
    settings: null,
    version: null,
    update: null,
    voiceOutput: null,
    voiceMode: null,
    view: null,
    shortcuts: null,
    models: null,
    modelsFolder: null,
    onboarding: null,
  };
}
