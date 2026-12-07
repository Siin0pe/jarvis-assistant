// The event streams written by `cargo test` from `jarvis-protocol`
// (`mock::scenarios`), loaded on demand. Never written by hand.

import type { EventEnvelope } from "../protocol/EventEnvelope";

const loaders = import.meta.glob<EventEnvelope[]>("../protocol/fixtures/*.json", { import: "default" });

function nameOf(path: string): string {
  return path.slice(path.lastIndexOf("/") + 1, -".json".length);
}

/** The fixtures available, by name, sorted. */
export function fixtureNames(): string[] {
  return Object.keys(loaders).map(nameOf).sort();
}

/** Loads a fixture; `null` when none has that name. */
export async function loadFixture(name: string): Promise<EventEnvelope[] | null> {
  const path = Object.keys(loaders).find((p) => nameOf(p) === name);
  return path === undefined ? null : await loaders[path]();
}
