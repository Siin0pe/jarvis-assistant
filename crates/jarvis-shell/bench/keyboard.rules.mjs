// The keyboard walk's rules on its list and its verdict. Pure functions,
// tested by `keyboard.test.mjs`.

/**
 * @typedef {{ tab: string } | { press: string } | { type: string } | { sent: Record<string, string> }
 *   | { focus: string } | { kept: true } | { shown: string } | { gone: string }} Step
 *
 * @typedef {object} Walk One screen of the list.
 * @property {string} name
 * @property {string} demo `?demo=` name.
 * @property {number} t Demo time, in ms.
 * @property {Record<string, string>} [query]
 * @property {{ width: number, height: number }} [viewport]
 * @property {Step[]} [before] Played before the walk and before each flow.
 * @property {boolean} [walk] `false`: flows only.
 * @property {{ name: string, steps: Step[] }[]} [flows]
 *
 * @typedef {object} Report What one entry showed.
 * @property {string} name
 * @property {boolean} walked Whether the screen was walked, not only its flows.
 * @property {{ id: string, name: string, inView: boolean, covered: string | null, marked: boolean }[]} stops
 * @property {string[]} missed Controls Tab never reached.
 * @property {string[]} missedBack Controls Shift+Tab never reached.
 * @property {string[]} mouseOnly Drawn as clickable, with no control.
 * @property {{ name: string, failed: string | null }[]} flows
 * @property {string[]} trapped Controls a key did not leave.
 * @property {string[]} errors Uncaught errors of the page.
 */

const STEPS = ["tab", "press", "type", "sent", "focus", "kept", "shown", "gone"];

/**
 * Checks the list and returns it; throws on the first entry that breaks a rule.
 *
 * @param {unknown} list
 * @returns {Walk[]}
 */
export function checkWalks(list) {
  if (!Array.isArray(list) || list.length === 0) throw new Error("the keyboard list is empty");
  const names = new Set();
  for (const entry of list) {
    const fail = (/** @type {string} */ why) => {
      throw new Error(`screen ${JSON.stringify(entry?.name)}: ${why}`);
    };
    if (typeof entry?.name !== "string" || !/^[a-z0-9-]+$/.test(entry.name)) fail("name must be lowercase letters, digits and -");
    if (names.has(entry.name)) fail("name is used twice");
    names.add(entry.name);
    const known = ["name", "demo", "t", "query", "viewport", "before", "walk", "flows"];
    for (const key of Object.keys(entry)) if (!known.includes(key)) fail(`unknown field ${key}`);
    if (typeof entry.demo !== "string" || !/^[a-z0-9_]+$/.test(entry.demo)) fail("demo must be a fixture or page name");
    if (!Number.isInteger(entry.t) || entry.t < 0) fail("t must be a whole number of ms, 0 or more");
    if (entry.walk === false && (entry.flows ?? []).length === 0) fail("checks nothing");
    for (const step of [...(entry.before ?? []), ...(entry.flows ?? []).flatMap((flow) => flow.steps)]) {
      const keys = Object.keys(step);
      if (keys.length !== 1 || !STEPS.includes(keys[0])) fail(`unknown step ${JSON.stringify(step)}`);
    }
  }
  return /** @type {Walk[]} */ (list);
}

/**
 * What a report shows that a person must look at, a line each.
 *
 * @param {Report} report
 * @returns {{ ok: boolean, lines: string[] }}
 */
export function verdict(report) {
  const lines = [
    ...(report.walked && report.stops.length === 0 ? ["no control to walk: is the screen drawn?"] : []),
    ...report.missed.map((name) => `Tab never reaches ${name}`),
    ...report.missedBack.map((name) => `Shift+Tab never reaches ${name}`),
    ...report.stops.filter((s) => !s.inView).map((s) => `focused outside the window: ${s.name}`),
    ...report.stops.filter((s) => s.inView && s.covered !== null).map((s) => `focused under ${s.covered}: ${s.name}`),
    ...report.stops.filter((s) => !s.marked).map((s) => `focus not drawn: ${s.name}`),
    ...report.trapped.map((where) => `focus trapped: ${where}`),
    ...report.mouseOnly.map((name) => `clickable for a mouse only: ${name}`),
    ...report.flows.filter((f) => f.failed !== null).map((f) => `flow « ${f.name} » stops at ${f.failed}`),
    ...report.errors.map((error) => `page error: ${error}`),
  ];
  return { ok: lines.length === 0, lines };
}
