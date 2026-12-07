// Reads the demo's address: `?demo=<name>&t=<ms>&speed=<x>&state&sources`,
// and for a page that replays a stream itself, `&stream=<fixture>&size=<px>`.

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
  /** For a page: the fixture it replays (`?demo=orb&stream=…`). */
  stream: string | null;
  /** For a page: the size it draws at, in CSS pixels. */
  size: number | null;
  /**
   * `&sources`: the Sources panel shows the demo's pages, which no core
   * event carries yet (JAR-170).
   */
  sources: boolean;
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
  const stream = params.get("stream");
  const t = params.get("t");
  const speed = params.get("speed");
  const size = params.get("size");
  return {
    name: fixtureName(name),
    atMs: t === null ? null : number("t", t, (v) => v >= 0),
    speed: speed === null ? 1 : number("speed", speed, (v) => v > 0),
    asText: params.has("state"),
    stream: stream === null ? null : fixtureName(stream),
    size: size === null ? null : number("size", size, (v) => v > 0),
    sources: params.has("sources"),
  };
}

function fixtureName(name: string): string {
  if (!/^[a-z0-9_]+$/.test(name)) throw new Error(`demo name ${JSON.stringify(name)} is not a fixture name`);
  return name;
}

function number(key: string, text: string, valid: (value: number) => boolean): number {
  const value = Number(text);
  if (text.trim() === "" || !Number.isFinite(value) || !valid(value)) {
    throw new Error(`demo parameter ${key}=${JSON.stringify(text)} is out of range`);
  }
  return value;
}
