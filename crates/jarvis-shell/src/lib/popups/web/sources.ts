// What the web search popup shows (JAR-161): the question, the answer with
// its numbered citations, and the sources. The core sends no such data yet:
// these types follow the `Sources` surface that JAR-169 proposes, and give
// way to the type generated from `jarvis-protocol` once it exists. Text and
// numbers only, never HTML.

/** A page the search found. */
export interface WebSource {
  /** The page's title, as the search service gave it. */
  title: string;
  /** The site, shown under the title (`brave.com`). */
  domain: string;
  /** The page's address, opened in the system's browser. */
  url: string;
  /** `false` for a page found but not read: the answer does not rest on it. */
  opened: boolean;
}

/** A run of the answer's text, or a citation of a source by its number (from 1). */
export type AnswerPart = { text: string } | { cite: number };

/** One web search and its answer. */
export interface WebAnswer {
  /** What the user asked. */
  question: string;
  /** What was sent to the search service. */
  query: string;
  /** The answer's paragraphs, each a sequence of parts. */
  answer: AnswerPart[][];
  /** The sources, numbered from 1 in this order. */
  sources: WebSource[];
}

/**
 * The address a source's link may carry: an `http:` or `https:` URL away
 * from this machine, else `null` and the source is shown without a link.
 * The shell opens nothing else either (`capabilities/default.json`): a
 * `javascript:` or `file:` address from a search result never reaches an
 * `href`, nor one of the HUD's own or a local service's.
 */
export function linkOf(url: string): string | null {
  let parsed: URL;
  try {
    parsed = new URL(url);
  } catch {
    return null;
  }
  if (parsed.protocol !== "https:" && parsed.protocol !== "http:") return null;
  return isLocal(parsed.hostname) ? null : parsed.href;
}

/**
 * Whether `hostname`, as `URL` gives it, is this machine or a network the
 * user does not browse by a link in a search result: `localhost` (a trailing
 * dot included), the HUD's `tauri.localhost`, and any IP address that is
 * loopback, unspecified, private, link-local or multicast, however it was
 * written. `URL` already reads `127.1`, `2130706433` and `0x7f.0.0.1` as
 * dotted IPv4, and `[::ffff:127.0.0.1]` as `[::ffff:7f00:1]`; what it gives
 * is read here as bytes. An IPv6 address that does not parse is refused.
 */
function isLocal(hostname: string): boolean {
  const host = hostname.toLowerCase().replace(/\.+$/, "");
  if (host === "localhost" || host.endsWith(".localhost")) return true;
  if (host.startsWith("[") && host.endsWith("]")) {
    const bytes = ipv6Bytes(host.slice(1, -1));
    return bytes === null || isLocalV6(bytes);
  }
  const v4 = ipv4Bytes(host);
  return v4 !== null && isLocalV4(v4);
}

/** The four bytes of a dotted IPv4 address, else `null` (a name). */
function ipv4Bytes(host: string): number[] | null {
  const match = /^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$/.exec(host);
  if (match === null) return null;
  const bytes = match.slice(1).map(Number);
  return bytes.every((byte) => byte <= 255) ? bytes : null;
}

/** `0.0.0.0/8`, `10/8`, `100.64/10`, `127/8`, `169.254/16`, `172.16/12`, `192.168/16`, and `224/3` up to the broadcast. */
function isLocalV4([a = 0, b = 0]: readonly number[]): boolean {
  return (
    a === 0 ||
    a === 10 ||
    a === 127 ||
    a >= 224 ||
    (a === 100 && b >= 64 && b <= 127) ||
    (a === 169 && b === 254) ||
    (a === 172 && b >= 16 && b <= 31) ||
    (a === 192 && b === 168)
  );
}

/** The sixteen bytes of an IPv6 address written without brackets, else `null`. */
function ipv6Bytes(text: string): number[] | null {
  const halves = text.split("::");
  if (halves.length > 2) return null;
  const groups = (part: string): number[] | null => {
    if (part === "") return [];
    const out: number[] = [];
    const pieces = part.split(":");
    for (const [index, piece] of pieces.entries()) {
      const v4 = piece.includes(".") && index === pieces.length - 1 ? ipv4Bytes(piece) : null;
      if (v4 !== null) {
        const [b0 = 0, b1 = 0, b2 = 0, b3 = 0] = v4;
        out.push(b0 * 256 + b1, b2 * 256 + b3);
      } else if (/^[0-9a-f]{1,4}$/.test(piece)) {
        out.push(Number.parseInt(piece, 16));
      } else {
        return null;
      }
    }
    return out;
  };
  const head = groups(halves[0] ?? "");
  const tail = halves.length === 2 ? groups(halves[1] ?? "") : [];
  if (head === null || tail === null) return null;
  const gap = 8 - head.length - tail.length;
  if (halves.length === 2 ? gap < 1 : gap !== 0) return null;
  const all = [...head, ...Array<number>(Math.max(gap, 0)).fill(0), ...tail];
  return all.flatMap((group) => [group >> 8, group & 0xff]);
}

/**
 * `::` and `::1`, the whole `::/96` (IPv4-compatible), an IPv4-mapped address
 * (`::ffff:0:0/96`) or a NAT64 (`64:ff9b::/96`) or 6to4 (`2002::/16`) one whose
 * IPv4 address is local, `fe80::/10`, `fec0::/10`, `fc00::/7` and `ff00::/8`.
 */
function isLocalV6(bytes: readonly number[]): boolean {
  const zeros = (from: number, to: number) => bytes.slice(from, to).every((byte) => byte === 0);
  const v4 = bytes.slice(12);
  if (zeros(0, 12)) return true;
  if (zeros(0, 10) && bytes[10] === 0xff && bytes[11] === 0xff) return isLocalV4(v4);
  if (bytes[0] === 0x00 && bytes[1] === 0x64 && bytes[2] === 0xff && bytes[3] === 0x9b && zeros(4, 12)) {
    return isLocalV4(v4);
  }
  if (bytes[0] === 0x20 && bytes[1] === 0x02) return isLocalV4(bytes.slice(2, 6));
  const [first = 0, second = 0] = bytes;
  return (
    (first === 0xfe && (second & 0x80) === 0x80) ||
    (first & 0xfe) === 0xfc ||
    first === 0xff
  );
}

/** The source a citation names, or `undefined` for a number out of range. */
export function citedSource(sources: readonly WebSource[], cite: number): WebSource | undefined {
  return Number.isInteger(cite) && cite >= 1 ? sources[cite - 1] : undefined;
}
