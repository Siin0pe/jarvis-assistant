// Reads the demo's address: `?demo=<name>&t=<ms>&speed=<x>&state`.

/** What `?demo=` asks for. */
export interface DemoParams {
  /** A fixture of `src/lib/protocol/fixtures/` or a page of `pages.ts`. */
  name: string;
  /** Stop the clock this many milliseconds after the first event. */
  atMs: number | null;
  /** Replay speed: 2 plays twice as fast. */
  speed: number;
  /** `&state`: the store shown as text instead of the full screen. */
  asText: boolean;
}

/**
 * Reads the demo parameters from a query string. `null` without `demo`;
 * an error on a `t` or `speed` that is not a number in range, rather than a
 * replay at another instant than the one asked for.
 */
export function parseDemoParams(search: string): DemoParams | null {
  const params = new URLSearchParams(search);
  const name = params.get("demo");
  if (name === null) return null;
  if (!/^[a-z0-9_]+$/.test(name)) throw new Error(`demo name ${JSON.stringify(name)} is not a fixture name`);
  const t = params.get("t");
  const speed = params.get("speed");
  return {
    name,
    atMs: t === null ? null : number("t", t, (v) => v >= 0),
    speed: speed === null ? 1 : number("speed", speed, (v) => v > 0),
    asText: params.has("state"),
  };
}

function number(key: string, text: string, valid: (value: number) => boolean): number {
  const value = Number(text);
  if (text.trim() === "" || !Number.isFinite(value) || !valid(value)) {
    throw new Error(`demo parameter ${key}=${JSON.stringify(text)} is out of range`);
  }
  return value;
}
