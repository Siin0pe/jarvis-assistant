// Tests of the comparison bench's rules and zone list: `node --test`.
import assert from "node:assert/strict";
import { readdir, readFile } from "node:fs/promises";
import path from "node:path";
import { test } from "node:test";

import { ZONES } from "./compare-zones.mjs";
import { MOCKUP_STATES } from "./compare-mockup.mjs";
import {
  SIZES,
  THEMES,
  ZONE_NAMES,
  checkZones,
  compareValue,
  themedDemo,
  formatNoDemoLine,
  formatPropertyLine,
  isMockupPage,
  mockupFolder,
  parseSizes,
  parseThemes,
  selectStates,
} from "./compare-rules.mjs";

const sampleZone = () => ({
  name: "layout",
  states: [
    {
      name: "rest",
      mockup: "rest",
      demo: { demo: "fullscreen", query: { fixture: "rest" }, t: 2000 },
      pairs: [{ name: "core.box", mockup: "#main .core", hud: ".core", props: ["left", "width"] }],
    },
  ],
});

const allZones = () => ZONE_NAMES.map((name) => (name === "layout" ? sampleZone() : { name, states: [{ ...sampleZone().states[0] }] }));

test("the versioned zones cover the twenty project zones and pass their rules", () => {
  assert.equal(checkZones(ZONES, MOCKUP_STATES), ZONES);
  assert.deepEqual(
    ZONES.map((zone) => zone.name),
    [...ZONE_NAMES],
  );
  assert.equal(ZONES.length, 20);
});

test("a zone list that misses a project zone is refused", () => {
  assert.throws(() => checkZones(allZones().slice(1), MOCKUP_STATES), /misses layout/);
});

test("an unknown zone, a duplicate zone or state is refused", () => {
  assert.throws(
    () => checkZones([{ ...sampleZone(), name: "nope" }, ...allZones().slice(1)], MOCKUP_STATES),
    /unknown zone/,
  );
  assert.throws(() => checkZones([sampleZone(), sampleZone(), ...allZones().slice(2)], MOCKUP_STATES), /declared twice/);
  const twice = sampleZone();
  twice.states.push({ ...twice.states[0] });
  assert.throws(() => checkZones([twice, ...allZones().slice(1)], MOCKUP_STATES), /state is declared twice/);
});

test("a typo in a state, a demo or a pair is refused by name", () => {
  const state = sampleZone().states[0];
  const badState = { ...sampleZone(), states: [{ ...state, pair: [] }] };
  assert.throws(() => checkZones([badState, ...allZones().slice(1)], MOCKUP_STATES), /unknown field pair/);
  const badMockup = { ...sampleZone(), states: [{ ...state, mockup: "nowhere" }] };
  assert.throws(() => checkZones([badMockup, ...allZones().slice(1)], MOCKUP_STATES), /unknown mockup state nowhere/);
  const badDemo = { ...sampleZone(), states: [{ ...state, demo: { demo: "fullscreen", t: 0, theme: "light" } }] };
  assert.throws(() => checkZones([badDemo, ...allZones().slice(1)], MOCKUP_STATES), /unknown demo field theme/);
  const badClick = { ...sampleZone(), states: [{ ...state, demo: { demo: "fullscreen", t: 0, click: "" } }] };
  assert.throws(() => checkZones([badClick, ...allZones().slice(1)], MOCKUP_STATES), /demo.click must be a selector/);
  const badProp = { ...sampleZone(), states: [{ ...state, pairs: [{ ...state.pairs[0], props: ["bogus"] }] }] };
  assert.throws(() => checkZones([badProp, ...allZones().slice(1)], MOCKUP_STATES), /unknown property "bogus"/);
  const empty = { ...sampleZone(), states: [{ ...state, pairs: [] }] };
  assert.throws(() => checkZones([empty, ...allZones().slice(1)], MOCKUP_STATES), /pairs must be a non-empty list/);
});

test("a null demo is accepted and reported as sans démo", () => {
  const noDemo = { ...sampleZone(), states: [{ ...sampleZone().states[0], demo: null }] };
  assert.doesNotThrow(() => checkZones([noDemo, ...allZones().slice(1)], MOCKUP_STATES));
  assert.match(formatNoDemoLine("layout", "rest"), /sans démo/);
});

test("--only selects a zone, a state or a comma-separated list, in declaration order", () => {
  assert.equal(selectStates(ZONES, undefined).length, ZONES.reduce((count, zone) => count + zone.states.length, 0));
  assert.deepEqual(
    selectStates(ZONES, "layout/rest").map(({ zone, state }) => `${zone.name}/${state.name}`),
    ["layout/rest"],
  );
  assert.equal(selectStates(ZONES, "layout").length, ZONES[0].states.length);
  assert.deepEqual(
    selectStates(ZONES, "core/rest,layout/rest").map(({ zone, state }) => `${zone.name}/${state.name}`),
    ["core/rest", "layout/rest"],
  );
  assert.throws(() => selectStates(ZONES, "layout/nowhere"), /unknown state nowhere in zone layout/);
  assert.throws(() => selectStates(ZONES, "nowhere"), /unknown zone nowhere; use --list/);
});

test("--size and --theme take only declared values, in canonical order", () => {
  assert.deepEqual(parseSizes(undefined), [...SIZES]);
  assert.deepEqual(
    parseSizes("960x600,1440x900").map((size) => size.name),
    ["1440x900", "960x600"],
  );
  assert.throws(() => parseSizes("800x600"), /unknown size 800x600; use one of 1440x900/);
  assert.deepEqual(parseThemes(undefined), [...THEMES]);
  assert.deepEqual(parseThemes("light"), ["light"]);
  assert.throws(() => parseThemes("blue"), /unknown theme blue; use dark or light/);
});

test("a position or size allows 2 px, a displayed text size 0.1 px, colours exact", () => {
  assert.equal(compareValue("left", 478, 480).ok, true);
  assert.equal(compareValue("left", 478, 480.01).ok, false);
  assert.equal(compareValue("font-size", 21, 21.1).ok, true);
  assert.equal(compareValue("font-size", 21, 21.11).ok, false);
  assert.equal(compareValue("border-left-width", 2, 1.99).ok, false);
  assert.equal(compareValue("color", "rgb(3, 8, 12)", "rgb(3, 8, 12)").ok, true);
  assert.equal(compareValue("color", "rgb(3, 8, 12)", "rgb(4, 8, 12)").ok, false);
  assert.equal(compareValue("text", "  Au   repos ", "Au repos").ok, true);
  assert.equal(compareValue("text", "Au repos", "En pause").ok, false);
});

test("a property report line gives both values, the delta and the tolerance", () => {
  const result = compareValue("left", 478, 480);
  const line = formatPropertyLine({
    zone: "layout",
    state: "rest",
    size: "1440x900",
    theme: "dark",
    pair: "core.box",
    property: "left",
    result,
  });
  assert.match(line, /^PASS layout\/rest 1440x900 dark core\.box\.left: mockup=478px hud=480px delta=2px tolerance=2px$/);
  const failed = formatPropertyLine({
    zone: "layout",
    state: "rest",
    size: "1440x900",
    theme: "dark",
    pair: "core.box",
    property: "left",
    result: compareValue("left", 478, 481),
  });
  assert.match(failed, /^FAIL /);
  assert.match(failed, /delta=3px tolerance=2px/);
});

test("the comparison output and the mockup folder are not versioned", async () => {
  const ignore = await readFile(new URL("../../../.gitignore", import.meta.url), "utf8");
  assert.match(ignore, /^crates\/jarvis-shell\/compare\/$/m);
  const pkg = JSON.parse(await readFile(new URL("../package.json", import.meta.url), "utf8"));
  assert.equal(pkg.scripts.compare, "node bench/compare.mjs");
  assert.match(pkg.scripts["test:bench"], /bench\/compare\.test\.mjs/);
});

test("a colour is compared whatever way Chromium writes it", () => {
  assert.equal(compareValue("color", "color(srgb 1 0.5 0 / 0.5)", "rgba(255, 128, 0, 0.5)").ok, true);
  assert.equal(compareValue("color", "rgb(1, 2, 3)", "rgba(1, 2, 3, 1)").ok, true);
  assert.equal(compareValue("color", "rgb(1, 2, 3)", "rgb(1, 2, 4)").ok, false);
});

test("a light capture asks the demo for the light theme", () => {
  assert.equal(themedDemo({ demo: "notes_window" }, "light").demo, "notes_window_light");
  assert.deepEqual(themedDemo({ demo: "edges", query: { fixture: "rest" } }, "light").query, {
    fixture: "rest",
    theme: "light",
  });
  assert.deepEqual(themedDemo({ demo: "edges" }, "dark"), { demo: "edges" });
});

test("every journey step where the mockup shows the download bar compares it", () => {
  const journey = ZONES.find((zone) => zone.name === "journey");
  for (const state of journey.states) {
    const step = Number(state.name.split("-")[1]);
    const compared = state.pairs.some((one) => one.name === "journey.download");
    assert.equal(compared, step >= 2 && step <= 5, state.name);
  }
});

test("every zone opens a demo page or a fixture that exists", async () => {
  const fixtures = new Set(
    (await readdir(new URL("../src/lib/protocol/fixtures/", import.meta.url))).map((file) => file.replace(/\.json$/, "")),
  );
  const source = await readFile(new URL("../src/lib/demo/pages.ts", import.meta.url), "utf8");
  const pages = new Set([...source.matchAll(/^ {2}([a-z0-9_]+):/gm)].map((found) => found[1]));
  // `pages.ts` builds these names from the screens of one component.
  const built = /^settings_(connection|theme)(_[a-z]+)*$/;
  for (const zone of ZONES) {
    for (const { name, demo } of zone.states) {
      if (demo === null) continue;
      const where = `${zone.name}/${name}`;
      assert.ok(pages.has(demo.demo) || fixtures.has(demo.demo) || built.test(demo.demo), `${where}: ${demo.demo}`);
      if (demo.query?.fixture !== undefined) assert.ok(fixtures.has(demo.query.fixture), `${where}: ${demo.query.fixture}`);
    }
  }
});

test("a relative mockup folder is read from where the command was typed", () => {
  assert.equal(mockupFolder("../mockup", "/work/repo"), path.resolve("/work/mockup"));
});

test("only the mockup's page is taken for the mockup, not the HUD's", async () => {
  const hud = await readFile(new URL("../index.html", import.meta.url), "utf8");
  assert.equal(isMockupPage(hud), false);
  assert.equal(isMockupPage('<div id="app"></div><button class="simbtn">Simuler</button>'), true);
});

test("a mockup at rest is compared with a HUD at rest", () => {
  const resting = ["bar-top", "bar-right", "minimal"];
  for (const zone of ZONES) {
    for (const state of zone.states) {
      if (state.demo === null || !resting.includes(state.mockup)) continue;
      assert.equal(state.demo.query?.fixture, "rest", `${zone.name}/${state.name}`);
    }
  }
});
