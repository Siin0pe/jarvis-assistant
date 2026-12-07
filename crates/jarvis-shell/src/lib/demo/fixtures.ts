// The event streams written by `cargo test` from `jarvis-protocol`
// (`mock::scenarios`), loaded on demand. Never written by hand.

import type { EventEnvelope } from "../protocol/EventEnvelope";

/** Each fixture's loader, by name. */
const loaders = new Map(
  Object.entries(
    import.meta.glob<EventEnvelope[]>("../protocol/fixtures/*.json", { import: "default" }),
  ).map(([path, load]) => [path.slice(path.lastIndexOf("/") + 1, -".json".length), load]),
);

/** The fixtures available, by name, sorted. */
export function fixtureNames(): string[] {
  return [...loaders.keys()].sort();
}

/** Loads a fixture; `null` when none has that name. */
export async function loadFixture(name: string): Promise<EventEnvelope[] | null> {
  const load = loaders.get(name);
  return load === undefined ? null : await load();
}
