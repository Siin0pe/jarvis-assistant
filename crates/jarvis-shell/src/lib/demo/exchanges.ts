// The demo's recorded exchanges (JAR-156): each command the history sends
// while it is scrolled and searched, with the answer `jarvis-protocol`'s
// mock store gave to it (`mock::history`), written by `cargo test` under
// `fixtures/exchanges/`. A command is answered by the exchange recorded
// for that exact command, never by an answer made up here. Dev only.

import type { Send } from "../bridge/send";
import type { Command } from "../protocol/Command";
import type { CommandOutcome } from "../protocol/CommandOutcome";

/** A fixture of `fixtures/exchanges/`. */
export interface ExchangeSet {
  /** The demo's now, in milliseconds since the Unix epoch. */
  nowMs: number;
  exchanges: { command: Command; outcome: CommandOutcome }[];
}

const loaders = new Map(
  Object.entries(
    import.meta.glob<ExchangeSet>("../protocol/fixtures/exchanges/*.json", { import: "default" }),
  ).map(([path, load]) => [path.slice(path.lastIndexOf("/") + 1, -".json".length), load]),
);

/** Loads the exchanges named `name`; `null` when none has that name. */
export async function loadExchanges(name: string): Promise<ExchangeSet | null> {
  const load = loaders.get(name);
  return load === undefined ? null : await load();
}

/** `value` as JSON with its keys sorted, so two equal commands give one text. */
export function canonical(value: unknown): string {
  return JSON.stringify(value, (_key, v: unknown) =>
    v !== null && typeof v === "object" && !Array.isArray(v)
      ? Object.fromEntries(Object.entries(v).sort(([a], [b]) => a.localeCompare(b)))
      : v,
  );
}

/**
 * A `send` that answers each command of `set` with its recorded outcome,
 * and every other command with `otherwise`.
 */
export function exchangeSend(set: ExchangeSet, otherwise: Send): Send {
  const answers = new Map(set.exchanges.map((e) => [canonical(e.command), e.outcome]));
  return async (command) => answers.get(canonical(command)) ?? (await otherwise(command));
}
