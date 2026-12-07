// The demo mode: `?demo=<name>` shows a demo page or replays a fixture into
// a store on a replay clock. Imported by `App.svelte` behind
// `import.meta.env.DEV` only, so a production build has none of it.

import type { Component } from "svelte";
import type { Source } from "../fullscreen/panels/sources";
import type { HudStore } from "../stores/hud.svelte";
import { replayFixture } from "./fixtureReplay";
import { fixtureNames } from "./fixtures";
import { demoPages } from "./pages";
import type { DemoParams } from "./params";
import { demoSources } from "./sources";

/** What a replay gives the screen it shows, besides the store. */
export interface ReplayProps {
  /** When the screen opened: the first event, where its entry starts. */
  openedAtMs: number;
  /** The Sources panel's pages, with `&sources` (no core event carries them yet, JAR-170). */
  sources: Source[];
}

/** What a demo address opens. */
export type Demo =
  | { kind: "page"; page: Component }
  | { kind: "replay"; store: HudStore; stop: () => void; props: ReplayProps };

/**
 * Opens the demo `params` asks for.
 *
 * @throws When no page or fixture has that name, or the fixture is empty.
 */
export async function startDemo(params: Pick<DemoParams, "name" | "atMs" | "speed"> & Partial<Pick<DemoParams, "sources">>): Promise<Demo> {
  // Own keys only: `constructor` and the like are not pages.
  const page = Object.hasOwn(demoPages, params.name) ? demoPages[params.name] : undefined;
  if (page !== undefined) return { kind: "page", page };
  const replay = await replayFixture(params.name, params);
  if (replay === null) {
    const known = [...Object.keys(demoPages), ...fixtureNames()].join(", ");
    throw new Error(`no demo named ${params.name}; known: ${known}`);
  }
  // The full screen opens with the replay: its entry starts at the first event.
  const props = { openedAtMs: replay.events[0].tsMs, sources: params.sources === true ? demoSources : [] };
  return { kind: "replay", store: replay.store, stop: replay.stop, props };
}
