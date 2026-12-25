import assert from "node:assert/strict";
import test from "node:test";

import { checked, lineCount, MAX_LINES, problems } from "./check-file-length.mjs";

test("counts lines as wc -l does, a last line without a newline included", () => {
  assert.equal(lineCount(""), 0);
  assert.equal(lineCount("a\n"), 1);
  assert.equal(lineCount("a\nb"), 2);
  assert.equal(lineCount("a\nb\n"), 2);
});

test("default limit allows 800 lines and refuses 801", () => {
  assert.equal(MAX_LINES, 800);
  assert.deepEqual(problems([{ path: "a.rs", lines: 800 }], []), []);
  assert.equal(problems([{ path: "a.rs", lines: 801 }], []).length, 1);
});

test("a file at the limit passes, one line past it fails", () => {
  assert.deepEqual(problems([{ path: "a.rs", lines: 3 }], [], 3), []);
  assert.equal(problems([{ path: "a.rs", lines: 4 }], [], 3).length, 1);
});

test("an allowed file may pass the limit", () => {
  const allowed = [{ path: "a.rs", reason: "agreed" }];
  assert.deepEqual(problems([{ path: "a.rs", lines: 4 }], allowed, 3), []);
});

test("an exception that no longer applies is reported", () => {
  const allowed = [
    { path: "short.rs", reason: "split since" },
    { path: "gone.rs", reason: "removed since" },
  ];
  assert.deepEqual(problems([{ path: "short.rs", lines: 2 }], allowed, 3), [
    "short.rs: listed in ALLOWED but not past 3 lines: remove the entry",
    "gone.rs: listed in ALLOWED but not past 3 lines: remove the entry",
  ]);
});

test("vendored, generated protocol and HUD test files are not checked", () => {
  assert.deepEqual(
    checked([
      "crates/a/src/lib.rs",
      "vendor/ptts/src/synth.rs",
      "vendored.rs",
      "crates/jarvis-shell/src/lib/protocol/Command.ts",
      "crates/jarvis-shell/src/lib/screens/Journey.svelte",
      "crates/jarvis-shell/src/lib/screens/Journey.test.ts",
    ]),
    ["crates/a/src/lib.rs", "vendored.rs", "crates/jarvis-shell/src/lib/screens/Journey.svelte"],
  );
});
