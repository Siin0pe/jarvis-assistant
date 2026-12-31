// The source numbers an answer cites, `[2]`, as parts the sources window makes
// a link of.

/**
 * `text` cut at each `[n]` naming one of `count` sources (from 1): text runs
 * and the numbers between them. A number out of range, or right after a Latin
 * letter or digit (`argv[1]`), stays as written.
 */
export function citedParts(text: string, count: number): (string | number)[] {
  const parts: (string | number)[] = [];
  let from = 0;
  for (const match of text.matchAll(/\[(\d{1,3})\]/g)) {
    const cite = Number(match[1]);
    if (cite < 1 || cite > count || /[A-Za-z0-9_]/.test(text.charAt(match.index - 1))) continue;
    parts.push(text.slice(from, match.index), cite);
    from = match.index + match[0].length;
  }
  parts.push(text.slice(from));
  return parts.filter((part) => part !== "");
}
