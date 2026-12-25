import assert from "node:assert/strict";
import { test } from "node:test";

import list from "./keyboard.list.mjs";
import { checkWalks, verdict } from "./keyboard.rules.mjs";

const clean = { name: "a", walked: true, stops: [{ id: "1", name: "b", inView: true, covered: null, marked: true }], missed: [], missedBack: [], mouseOnly: [], trapped: [], flows: [{ name: "f", failed: null }], errors: [] };

test("the keyboard list is well formed", () => {
  assert.equal(checkWalks(list), list);
});

test("a broken entry is refused", () => {
  const entry = { name: "a", demo: "nav", t: 0 };
  for (const [broken, why] of [
    [[], /empty/],
    [[entry, entry], /used twice/],
    [[{ ...entry, t: -1 }], /whole number/],
    [[{ ...entry, extra: 1 }], /unknown field/],
    [[{ ...entry, walk: false }], /checks nothing/],
    [[{ ...entry, flows: [{ name: "f", steps: [{ click: "x" }] }] }], /unknown step/],
  ]) {
    assert.throws(() => checkWalks(broken), why);
  }
});

test("a clean report is ok", () => {
  assert.deepEqual(verdict(clean), { ok: true, lines: [] });
});

test("each finding gives its line", () => {
  const stop = clean.stops[0];
  for (const report of [
    { ...clean, missed: ["x"] },
    { ...clean, missedBack: ["x"] },
    { ...clean, stops: [{ ...stop, inView: false }] },
    { ...clean, stops: [{ ...stop, covered: "div" }] },
    { ...clean, stops: [{ ...stop, marked: false }] },
    { ...clean, mouseOnly: ["x"] },
    { ...clean, trapped: ["x"] },
    { ...clean, flows: [{ name: "f", failed: "x" }] },
    { ...clean, errors: ["x"] },
    { ...clean, stops: [] },
  ]) {
    const { ok, lines } = verdict(report);
    assert.equal(ok, false);
    assert.equal(lines.length, 1);
  }
});
