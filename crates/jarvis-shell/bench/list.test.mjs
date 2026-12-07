// Tests of the capture bench's list rules (JAR-134): `node --test`.
import assert from "node:assert/strict";
import { test } from "node:test";

import { GIF_BUDGET_BYTES, GIF_MIN_WIDTH, checkList, demoPath, frameTimes, nextGifWidth } from "./list.mjs";
import list from "./screens.list.mjs";

const still = { name: "orb", title: "Orbe", demo: "listening", t: 500 };

test("the versioned list passes its own rules", () => {
  assert.equal(checkList(list), list);
});

test("a still capture without a fixed instant is refused", () => {
  const { t: _t, ...entry } = still;
  assert.throws(() => checkList([entry]), /t must be/);
});

test("a name used twice is refused", () => {
  assert.throws(() => checkList([still, still]), /used twice/);
});

test("an unknown field is refused, so a typo is not ignored", () => {
  assert.throws(() => checkList([{ ...still, mockups: {} }]), /unknown field mockups/);
  assert.throws(() => checkList([{ ...still, flags: ["a&b"] }]), /flags/);
});

test("an animation outside 2 to 6 s or 15 to 30 fps is refused", () => {
  const at = (animation) => () => checkList([{ ...still, animation }]);
  assert.throws(at({ fromMs: 0, durationMs: 1999, fps: 15 }), /durationMs/);
  assert.throws(at({ fromMs: 0, durationMs: 6001, fps: 15 }), /durationMs/);
  assert.throws(at({ fromMs: 0, durationMs: 2000, fps: 14 }), /fps/);
  assert.throws(at({ fromMs: 0, durationMs: 2000, fps: 31 }), /fps/);
  assert.doesNotThrow(at({ fromMs: 0, durationMs: 6000, fps: 30 }));
});

test("a mockup outside docs/design/mockups is refused", () => {
  const mockup = { board: "../secret.png", x: 0, y: 0, width: 10, height: 10 };
  assert.throws(() => checkList([{ ...still, mockup }]), /mockup.board/);
});

test("the demo address carries the instant", () => {
  assert.equal(demoPath(still, 1234), "/?demo=listening&t=1234");
  assert.equal(demoPath({ ...still, query: { fixture: "answer_stream" } }, 5), "/?demo=listening&fixture=answer_stream&t=5");
  assert.equal(demoPath({ ...still, flags: ["sources"] }, 0), "/?demo=listening&t=0&sources");
});

test("frames cover the duration at the asked rate, from the first instant", () => {
  const times = frameTimes({ fromMs: 1000, durationMs: 2000, fps: 15 });
  assert.equal(times.length, 30);
  assert.equal(times[0], 1000);
  assert.equal(times[1], 1067);
  assert.equal(times.at(-1), 1000 + Math.round((29 * 1000) / 15));
});

test("a GIF within its budget keeps its width", () => {
  assert.equal(nextGifWidth(GIF_BUDGET_BYTES, 720), null);
});

test("a GIF four times too heavy is made less than half as wide", () => {
  const next = nextGifWidth(GIF_BUDGET_BYTES * 4, 720);
  assert.equal(next, Math.floor(720 * 0.5 * 0.95));
});

test("a GIF that would go under the narrowest width fails", () => {
  assert.throws(() => nextGifWidth(GIF_BUDGET_BYTES * 100, 720), new RegExp(`${GIF_MIN_WIDTH} px`));
});

test("a null optional field is refused by name", () => {
  for (const field of ["viewport", "mockup", "animation"]) {
    assert.throws(() => checkList([{ ...still, [field]: null }]), new RegExp(`"orb": ${field} must be an object`));
  }
});

test("a query cannot set the demo or its instant, nor hold another address", () => {
  assert.doesNotThrow(() => checkList([{ ...still, query: { fixture: "long_answer" } }]));
  assert.throws(() => checkList([{ ...still, query: { t: "5" } }]), /query.t is set by the bench/);
  assert.throws(() => checkList([{ ...still, query: { fixture: "a&b" } }]), /lowercase names and values/);
});
