// The demo mode: `?demo=<name>` shows a demo page or replays a fixture into
// a store on a replay clock. Imported by `App.svelte` behind
// `import.meta.env.DEV` only, so a production build has none of it.

import type { Component } from "svelte";
import { HudStore } from "../stores/hud.svelte";
import { fixtureNames, loadFixture } from "./fixtures";
import { demoPages } from "./pages";
import type { DemoParams } from "./params";
import { ReplayClock, ReplaySource } from "./replay";

/** What a demo address opens. */
export type Demo =
  | { kind: "page"; page: Component }
  | { kind: "replay"; store: HudStore; stop: () => void };

/**
 * Opens the demo `params` asks for.
 *
 * @throws When no page or fixture has that name, or the fixture is empty.
 */
export async function startDemo(params: Pick<DemoParams, "name" | "atMs" | "speed">): Promise<Demo> {
  // Own keys only: `constructor` and the like are not pages.
  const page = Object.hasOwn(demoPages, params.name) ? demoPages[params.name] : undefined;
  if (page !== undefined) return { kind: "page", page };
  const events = await loadFixture(params.name);
  if (events === null) {
    const known = [...Object.keys(demoPages), ...fixtureNames()].join(", ");
    throw new Error(`no demo named ${params.name}; known: ${known}`);
  }
  if (events.length === 0) throw new Error(`demo ${params.name} has no event`);
  const clock = new ReplayClock(events[0].tsMs, params.atMs, params.speed);
  const store = new HudStore(clock);
  const stop = store.connect(new ReplaySource(events, clock));
  return { kind: "replay", store, stop };
}
