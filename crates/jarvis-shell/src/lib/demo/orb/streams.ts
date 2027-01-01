// Which demo stream shows each state of the orb, and from when after its
// first event: the frame `?demo=orbs` draws, and what `orb/state.test.ts`
// checks it draws.

import type { OrbState } from "../../orb/state";

/** Each state's stream, and the instant that shows it. */
export const ORB_STREAMS: Record<OrbState, { name: string; atMs: number }> = {
  rest: { name: "rest", atMs: 0 },
  paused: { name: "paused", atMs: 500 },
  listening: { name: "listening", atMs: 1_000 },
  thinking: { name: "thinking", atMs: 1_800 },
  speaking: { name: "speaking", atMs: 1_500 },
  waiting: { name: "permission_ask", atMs: 1_000 },
  waking: { name: "model_starting", atMs: 0 },
  down: { name: "model_down", atMs: 2_500 },
};
