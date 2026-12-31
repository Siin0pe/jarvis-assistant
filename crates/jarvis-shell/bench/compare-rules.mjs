// The HUD comparison bench's rules: what a zone may declare, the tolerances
// and the report lines. Pure functions, tested by `compare.test.mjs`.

import path from "node:path";

/** The window sizes the comparison runs by default. */
export const SIZES = Object.freeze([
  Object.freeze({ name: "1440x900", width: 1440, height: 900 }),
  Object.freeze({ name: "1920x1080", width: 1920, height: 1080 }),
  Object.freeze({ name: "1280x800", width: 1280, height: 800 }),
  Object.freeze({ name: "960x600", width: 960, height: 600 }),
]);

/** The themes the comparison runs by default, darker first. */
export const THEMES = Object.freeze(["dark", "light"]);

/** The twenty zones of the HUD redesign. */
export const ZONE_NAMES = Object.freeze([
  "layout",
  "corners",
  "bar",
  "answer",
  "sides",
  "core",
  "card",
  "notices",
  "function-window",
  "function-pages",
  "reader",
  "results",
  "orb",
  "settings-frame",
  "settings-functions",
  "connection",
  "settings-rows",
  "settings-columns",
  "history",
  "journey",
]);

/** Geometry tolerances: 2 px on positions and sizes. */
const POSITION_PX = 2;

/** Displayed text size tolerance: 0.1 px. */
const FONT_PX = 0.1;

/**
 * Properties a pair may ask for, their kind and their tolerance.
 * Positions and sizes allow 2 px; colours, strokes, weights and text are exact;
 * a displayed text size allows 0.1 px.
 */
export const PROPERTIES = Object.freeze({
  left: Object.freeze({ kind: "number", unit: "px", tolerance: POSITION_PX }),
  top: Object.freeze({ kind: "number", unit: "px", tolerance: POSITION_PX }),
  right: Object.freeze({ kind: "number", unit: "px", tolerance: POSITION_PX }),
  bottom: Object.freeze({ kind: "number", unit: "px", tolerance: POSITION_PX }),
  width: Object.freeze({ kind: "number", unit: "px", tolerance: POSITION_PX }),
  height: Object.freeze({ kind: "number", unit: "px", tolerance: POSITION_PX }),
  "font-size": Object.freeze({ kind: "number", unit: "px", tolerance: FONT_PX }),
  "border-top-width": Object.freeze({ kind: "number", unit: "px", tolerance: 0 }),
  "border-right-width": Object.freeze({ kind: "number", unit: "px", tolerance: 0 }),
  "border-bottom-width": Object.freeze({ kind: "number", unit: "px", tolerance: 0 }),
  "border-left-width": Object.freeze({ kind: "number", unit: "px", tolerance: 0 }),
  color: Object.freeze({ kind: "colour", tolerance: 0 }),
  "background-color": Object.freeze({ kind: "colour", tolerance: 0 }),
  "border-top-color": Object.freeze({ kind: "colour", tolerance: 0 }),
  "border-right-color": Object.freeze({ kind: "colour", tolerance: 0 }),
  "border-bottom-color": Object.freeze({ kind: "colour", tolerance: 0 }),
  "border-left-color": Object.freeze({ kind: "colour", tolerance: 0 }),
  "font-family": Object.freeze({ kind: "exact", tolerance: 0 }),
  "font-weight": Object.freeze({ kind: "exact", tolerance: 0 }),
  text: Object.freeze({ kind: "text", tolerance: 0 }),
});

/** Properties measured from the element's rectangle. */
export const GEOMETRY = Object.freeze(["left", "top", "right", "bottom", "width", "height"]);

/**
 * The mockup folder, a relative one read from where the command was typed:
 * `npm -w` runs the script from the workspace and keeps that place in
 * `INIT_CWD`.
 *
 * @param {string} folder
 * @param {string} cwd
 */
export function mockupFolder(folder, cwd) {
  return path.resolve(cwd, folder);
}

/**
 * Whether an `index.html` is the validated mockup: it holds the app's root and
 * the « Simuler » button the bench drives, which the HUD's own page does not.
 *
 * @param {string} html
 */
export function isMockupPage(html) {
  return html.includes('id="app"') && html.includes('class="simbtn"');
}

/**
 * A comparison pair of one mockup element and one HUD element.
 *
 * @param {string} name
 * @param {any} mockup
 * @param {any} hud
 * @param {string[]} props
 * @param {{ anchor?: { mockup: any, hud: any } }} [extra]
 */
export function pair(name, mockup, hud, props, extra = {}) {
  return { name, mockup, hud, props, ...extra };
}

/**
 * Checks the zone declarations and returns them. Throws on the first zone,
 * state or pair that breaks a rule, naming it, so a typo fails before any
 * browser starts.
 *
 * @param {unknown} zones
 * @param {Record<string, unknown>} mockupStates
 * @returns {any[]}
 */
export function checkZones(zones, mockupStates) {
  if (!Array.isArray(zones) || zones.length === 0) throw new Error("the zone list is empty");
  const names = new Set();
  for (const zone of zones) {
    if (typeof zone !== "object" || zone === null) throw new Error("zone must be an object");
    for (const key of Object.keys(zone)) {
      if (!["name", "states"].includes(key)) throw new Error(`zone ${JSON.stringify(zone.name)}: unknown field ${key}`);
    }
    const where = `zone ${JSON.stringify(zone.name)}`;
    if (typeof zone.name !== "string" || !/^[a-z0-9-]+$/.test(zone.name)) {
      throw new Error(`${where}: name must be lowercase letters, digits and -`);
    }
    if (!ZONE_NAMES.includes(zone.name)) throw new Error(`${where}: unknown zone`);
    if (names.has(zone.name)) throw new Error(`${where}: zone is declared twice`);
    names.add(zone.name);
    if (!Array.isArray(zone.states) || zone.states.length === 0) {
      throw new Error(`${where}: states must be a non-empty list`);
    }
    const stateNames = new Set();
    for (const state of zone.states) {
      checkState(zone.name, state, stateNames, mockupStates);
    }
  }
  const missing = ZONE_NAMES.filter((name) => !names.has(name));
  if (missing.length > 0) throw new Error(`the zone list misses ${missing.join(", ")}`);
  const extra = [...names].filter((name) => !ZONE_NAMES.includes(name));
  if (extra.length > 0) throw new Error(`the zone list declares unknown zones ${extra.join(", ")}`);
  return /** @type {any[]} */ (zones);
}

/**
 * @param {string} zone
 * @param {any} state
 * @param {Set<string>} seen
 * @param {Record<string, unknown>} mockupStates
 */
function checkState(zone, state, seen, mockupStates) {
  if (typeof state !== "object" || state === null) {
    throw new Error(`zone ${zone}: state must be an object`);
  }
  const where = `zone ${zone}, state ${JSON.stringify(state.name)}`;
  for (const key of Object.keys(state)) {
    if (!["name", "mockup", "demo", "pairs"].includes(key)) throw new Error(`${where}: unknown field ${key}`);
  }
  if (typeof state.name !== "string" || !/^[a-z0-9-]+$/.test(state.name)) {
    throw new Error(`${where}: state name must be lowercase letters, digits and -`);
  }
  if (seen.has(state.name)) throw new Error(`${where}: state is declared twice`);
  seen.add(state.name);
  if (typeof state.mockup !== "string" || state.mockup === "") {
    throw new Error(`${where}: mockup must name a mockup state`);
  }
  if (!Object.hasOwn(mockupStates, state.mockup)) {
    throw new Error(`${where}: unknown mockup state ${state.mockup}`);
  }
  checkDemo(where, state.demo);
  if (!Array.isArray(state.pairs) || state.pairs.length === 0) {
    throw new Error(`${where}: pairs must be a non-empty list`);
  }
  const pairNames = new Set();
  for (const pair of state.pairs) {
    checkPair(where, pair, pairNames);
  }
}

/**
 * @param {string} where
 * @param {any} demo
 */
function checkDemo(where, demo) {
  if (demo === null) return;
  if (typeof demo !== "object") throw new Error(`${where}: demo must be an object or null`);
  for (const key of Object.keys(demo)) {
    if (!["demo", "query", "t", "flags", "click"].includes(key)) throw new Error(`${where}: unknown demo field ${key}`);
  }
  if (typeof demo.demo !== "string" || !/^[a-z0-9_]+$/.test(demo.demo)) {
    throw new Error(`${where}: demo.demo must be a demo page or fixture name`);
  }
  if (!Number.isInteger(demo.t) || demo.t < 0) {
    throw new Error(`${where}: demo.t must be a whole number of ms, 0 or more`);
  }
  if (demo.click !== undefined && (typeof demo.click !== "string" || demo.click === "")) {
    throw new Error(`${where}: demo.click must be a selector`);
  }
  if (demo.query !== undefined) {
    if (typeof demo.query !== "object" || demo.query === null) {
      throw new Error(`${where}: demo.query must be an object`);
    }
    for (const [key, value] of Object.entries(demo.query)) {
      if (["demo", "t"].includes(key)) throw new Error(`${where}: demo.query.${key} is set by the bench`);
      if (!/^[a-z]+$/.test(key) || typeof value !== "string" || !/^[a-z0-9_]+$/.test(value)) {
        throw new Error(`${where}: demo.query holds lowercase names and values`);
      }
    }
  }
  if (demo.flags !== undefined) {
    const flags = demo.flags;
    if (!Array.isArray(flags) || !flags.every((flag) => typeof flag === "string" && /^[a-z]+$/.test(flag))) {
      throw new Error(`${where}: demo.flags must be lowercase words`);
    }
  }
}

/**
 * @param {string} where
 * @param {any} pair
 * @param {Set<string>} names
 */
function checkPair(where, pair, names) {
  if (typeof pair !== "object" || pair === null) throw new Error(`${where}: pair must be an object`);
  const label = typeof pair.name === "string" && pair.name !== "" ? `pair ${pair.name}` : "pair";
  for (const key of Object.keys(pair)) {
    if (!["name", "mockup", "hud", "props", "anchor"].includes(key)) {
      throw new Error(`${where}, ${label}: unknown field ${key}`);
    }
  }
  if (typeof pair.name !== "string" || !/^[a-z0-9][a-z0-9.-]*$/.test(pair.name)) {
    throw new Error(`${where}: pair name must be lowercase letters, digits, dots and -`);
  }
  if (names.has(pair.name)) throw new Error(`${where}: pair ${pair.name} is declared twice`);
  names.add(pair.name);
  checkTarget(where, pair.name, "mockup", pair.mockup);
  checkTarget(where, pair.name, "hud", pair.hud);
  if (!Array.isArray(pair.props) || pair.props.length === 0) {
    throw new Error(`${where}, pair ${pair.name}: props must be a non-empty list`);
  }
  const props = new Set();
  for (const property of pair.props) {
    if (typeof property !== "string" || !Object.hasOwn(PROPERTIES, property)) {
      throw new Error(`${where}, pair ${pair.name}: unknown property ${JSON.stringify(property)}`);
    }
    if (props.has(property)) throw new Error(`${where}, pair ${pair.name}: property ${property} is listed twice`);
    props.add(property);
  }
  if (pair.anchor !== undefined) {
    if (typeof pair.anchor !== "object" || pair.anchor === null) {
      throw new Error(`${where}, pair ${pair.name}: anchor must be an object with mockup and hud`);
    }
    const keys = Object.keys(pair.anchor);
    if (keys.length !== 2 || !keys.includes("mockup") || !keys.includes("hud")) {
      throw new Error(`${where}, pair ${pair.name}: anchor must hold mockup and hud`);
    }
    checkTarget(where, pair.name, "anchor.mockup", pair.anchor.mockup);
    checkTarget(where, pair.name, "anchor.hud", pair.anchor.hud);
  }
}

/**
 * A target as an object, so a string selector and an equivalent object share
 * one measurement.
 *
 * @param {string | { selector: string, pseudo?: string, frame?: string }} target
 */
export function targetOf(target) {
  return typeof target === "string" ? { selector: target } : target;
}

/** @param {any} target */
export function targetKey(target) {
  return JSON.stringify(targetOf(target));
}

/**
 * @param {string} where
 * @param {string} pair
 * @param {string} field
 * @param {any} target
 */
function checkTarget(where, pair, field, target) {
  if (typeof target === "string") {
    if (target.trim() === "") throw new Error(`${where}, pair ${pair}: ${field} selector is empty`);
    return;
  }
  if (typeof target !== "object" || target === null) {
    throw new Error(`${where}, pair ${pair}: ${field} must be a selector or an object`);
  }
  const label = `${where}, pair ${pair}: ${field}`;
  for (const key of Object.keys(target)) {
    if (!["selector", "pseudo", "frame"].includes(key)) throw new Error(`${label}: unknown field ${key}`);
  }
  if (typeof target.selector !== "string" || target.selector.trim() === "") {
    throw new Error(`${label}: selector is empty`);
  }
  if (target.pseudo !== undefined && (typeof target.pseudo !== "string" || !/^::[a-z-]+$/.test(target.pseudo))) {
    throw new Error(`${label}: pseudo must be a CSS pseudo-element such as ::before`);
  }
  if (target.frame !== undefined && (typeof target.frame !== "string" || !/^[a-z-]+$/.test(target.frame))) {
    throw new Error(`${label}: frame must name a frame such as plugin`);
  }
}

/**
 * The zones and states `--only` selects, in declaration order. `--only`
 * accepts a zone, `zone/state`, or a comma-separated list of both.
 *
 * @param {any[]} zones
 * @param {string | undefined} only
 * @returns {{ zone: any, state: any }[]}
 */
export function selectStates(zones, only) {
  if (only === undefined) {
    return zones.flatMap((zone) => zone.states.map((state) => ({ zone, state })));
  }
  const tokens = only.split(",").map((token) => token.trim());
  if (tokens.some((token) => token === "")) throw new Error("--only is empty");
  const selected = [];
  const wanted = new Set();
  for (const token of tokens) {
    const slash = token.indexOf("/");
    if (slash === -1) {
      const zone = zones.find((one) => one.name === token);
      if (zone === undefined) throw new Error(`unknown zone ${token}; use --list to see the zones and states`);
      for (const state of zone.states) {
        const key = `${zone.name}/${state.name}`;
        if (!wanted.has(key)) {
          wanted.add(key);
          selected.push({ zone, state });
        }
      }
    } else {
      const zoneName = token.slice(0, slash);
      const stateName = token.slice(slash + 1);
      const zone = zones.find((one) => one.name === zoneName);
      if (zone === undefined) throw new Error(`unknown zone ${zoneName}; use --list to see the zones and states`);
      const state = zone.states.find((one) => one.name === stateName);
      if (state === undefined) {
        throw new Error(`unknown state ${stateName} in zone ${zoneName}; use --list to see the states`);
      }
      const key = `${zone.name}/${state.name}`;
      if (!wanted.has(key)) {
        wanted.add(key);
        selected.push({ zone, state });
      }
    }
  }
  return selected;
}

/**
 * The sizes `--size` asks for, in their declared order.
 *
 * @param {string | undefined} input
 * @returns {any[]}
 */
export function parseSizes(input) {
  if (input === undefined) return [...SIZES];
  const wanted = input.split(",").map((name) => name.trim());
  if (wanted.some((name) => name === "")) throw new Error("--size is empty");
  for (const name of wanted) {
    if (!SIZES.some((size) => size.name === name)) {
      throw new Error(`unknown size ${name}; use one of ${SIZES.map((size) => size.name).join(", ")}`);
    }
  }
  return SIZES.filter((size) => wanted.includes(size.name));
}

/**
 * The themes `--theme` asks for, darker first.
 *
 * @param {string | undefined} input
 * @returns {string[]}
 */
export function parseThemes(input) {
  if (input === undefined) return [...THEMES];
  const wanted = input.split(",").map((name) => name.trim());
  if (wanted.some((name) => name === "")) throw new Error("--theme is empty");
  for (const name of wanted) {
    if (!THEMES.includes(name)) throw new Error(`unknown theme ${name}; use dark or light`);
  }
  return THEMES.filter((theme) => wanted.includes(theme));
}

/** The demo pages that pick the light theme by their name (`demo/pages.ts`). */
const LIGHT_BY_NAME =
  /^(function_window|function_window_study|mail_templates_window|files_window|notes_window|settings_connection(_[a-z]+)*)$/;

/**
 * The demo entry to open for a theme: the light page of a demo that has one,
 * else the same page asked for the light theme.
 *
 * @param {{ demo: string, query?: Record<string, string> }} demo
 * @param {string} theme
 */
export function themedDemo(demo, theme) {
  if (theme !== "light") return demo;
  if (LIGHT_BY_NAME.test(demo.demo)) return { ...demo, demo: `${demo.demo}_light` };
  return { ...demo, query: { ...demo.query, theme: "light" } };
}

/**
 * Judges one measured property against its tolerance.
 *
 * @param {string} property
 * @param {any} mockup
 * @param {any} hud
 * @returns {{ ok: boolean, mockupText: string, hudText: string, deltaText: string, toleranceText: string }}
 */
export function compareValue(property, mockup, hud) {
  const rule = PROPERTIES[property];
  if (rule === undefined) throw new Error(`unknown property ${property}`);
  if (rule.kind === "number") {
    const m = typeof mockup === "number" ? mockup : Number.NaN;
    const h = typeof hud === "number" ? hud : Number.NaN;
    const ok = Number.isFinite(m) && Number.isFinite(h) && Math.abs(m - h) <= rule.tolerance + 1e-9;
    const delta = Number.isFinite(m) && Number.isFinite(h) ? Math.abs(m - h) : Number.NaN;
    return {
      ok,
      mockupText: numberText(m, rule.unit),
      hudText: numberText(h, rule.unit),
      deltaText: numberText(delta, rule.unit),
      toleranceText: numberText(rule.tolerance, rule.unit),
    };
  }
  const read = (value) => {
    if (rule.kind === "text") return normalizedText(value);
    const written = String(value ?? "").trim();
    return rule.kind === "colour" ? normalizedColour(written) : written;
  };
  const m = read(mockup);
  const h = read(hud);
  const ok = m === h;
  return {
    ok,
    mockupText: rule.kind === "text" ? JSON.stringify(m) : m,
    hudText: rule.kind === "text" ? JSON.stringify(h) : h,
    deltaText: ok ? "0" : "different",
    toleranceText: "exact",
  };
}

/**
 * Chromium writes one colour as `rgb()`, `rgba()` or, out of `color-mix`, as
 * `color(srgb …)`. All three become one `rgba()`; anything else is kept.
 *
 * @param {string} value
 */
function normalizedColour(value) {
  const found = /^(rgba?|color)\((?:srgb )?([^)]*)\)$/.exec(value);
  if (found === null || (found[1] === "color" && !value.startsWith("color(srgb "))) return value;
  const parts = found[2].split(/[\s,/]+/).filter(Boolean).map(Number);
  if (parts.length < 3 || parts.length > 4 || !parts.every(Number.isFinite)) return value;
  const scale = found[1] === "color" ? 255 : 1;
  const [red, green, blue] = parts.slice(0, 3).map((part) => Math.round(part * scale));
  return `rgba(${red}, ${green}, ${blue}, ${Math.round((parts[3] ?? 1) * 1000) / 1000})`;
}

/**
 * @param {unknown} value
 */
function normalizedText(value) {
  return String(value ?? "").replace(/\s+/g, " ").trim();
}

/**
 * @param {number} value
 * @param {string} unit
 */
function numberText(value, unit) {
  if (!Number.isFinite(value)) return "missing";
  const rounded = Math.round(value * 100) / 100;
  const text = Number.isInteger(rounded) ? String(rounded) : rounded.toFixed(2).replace(/0+$/, "").replace(/\.$/, "");
  return `${text}${unit}`;
}

/**
 * One report line per measured property.
 *
 * @param {{ zone: string, state: string, size: string, theme: string, pair: string, property: string,
 *   result: { ok: boolean, mockupText: string, hudText: string, deltaText: string, toleranceText: string } }} input
 */
export function formatPropertyLine({ zone, state, size, theme, pair, property, result }) {
  const status = result.ok ? "PASS" : "FAIL";
  return (
    `${status} ${zone}/${state} ${size} ${theme} ${pair}.${property}: ` +
    `mockup=${result.mockupText} hud=${result.hudText} delta=${result.deltaText} tolerance=${result.toleranceText}`
  );
}

/**
 * @param {{ zone: string, state: string, size: string, theme: string, pair: string, side: string, target: unknown }} input
 */
export function formatMissingLine({ zone, state, size, theme, pair, side, target }) {
  return `FAIL ${zone}/${state} ${size} ${theme} ${pair}: missing ${side} element ${describeTarget(target)}`;
}

/**
 * @param {unknown} target
 */
export function describeTarget(target) {
  if (typeof target === "string") return JSON.stringify(target);
  if (typeof target === "object" && target !== null) {
    const parts = [JSON.stringify(target.selector)];
    if (target.pseudo !== undefined) parts.push(target.pseudo);
    if (target.frame !== undefined) parts.push(`frame ${target.frame}`);
    return parts.join(" ");
  }
  return JSON.stringify(target);
}

/**
 * @param {string} zone
 * @param {string} state
 */
export function formatNoDemoLine(zone, state) {
  return `NO DEMO ${zone}/${state}: sans démo`;
}

/**
 * @param {string} zone
 * @param {string} state
 * @param {string} size
 * @param {string} theme
 * @param {string} message
 */
export function formatErrorLine(zone, state, size, theme, message) {
  return `FAIL ${zone}/${state} ${size} ${theme}: ${message}`;
}

/**
 * @param {{ zone: string, state: string, size: string, theme: string, path: string }} input
 */
export function formatImageLine({ zone, state, size, theme, path }) {
  return `IMAGE ${zone}/${state} ${size} ${theme}: ${path}`;
}

/**
 * @param {number} failures
 * @param {number} captures
 */
export function formatSummary(failures, captures) {
  return `${captures} capture(s), ${failures} failure(s)`;
}
