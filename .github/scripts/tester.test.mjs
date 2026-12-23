// What `scripts/dev/tester.mjs` refuses, on every system: it never empties a
// folder it did not make, and ends nothing it did not start. Driving the app
// itself needs Windows, a build and a model: not covered here.

import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const SCRIPT = fileURLToPath(new URL("../../scripts/dev/tester.mjs", import.meta.url));

/** Runs the script on a new folder that holds one file of someone else's. */
function onForeignFolder(t, ...args) {
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), "tester-test-"));
  t.after(() => fs.rmSync(folder, { recursive: true }));
  const kept = path.join(folder, "kept.txt");
  fs.writeFileSync(kept, "mine");
  const run = spawnSync(process.execPath, [SCRIPT, ...args], {
    encoding: "utf8",
    env: { ...process.env, JARVIS_TESTER_DIR: folder },
  });
  return { ...run, files: fs.readdirSync(folder), kept: fs.readFileSync(kept, "utf8") };
}

test("start --fresh refuses a folder the script did not make, and leaves it whole", (t) => {
  const { status, stderr, files, kept } = onForeignFolder(t, "start", "--fresh");
  assert.equal(status, 1);
  assert.match(stderr, /was not made by this script: not emptied/);
  assert.deepEqual([files, kept], [["kept.txt"], "mine"]);
});

test("stop ends nothing when the script started nothing", (t) => {
  const { status, stdout, stderr, files } = onForeignFolder(t, "stop");
  assert.equal(status, 1);
  assert.match(stderr, /nothing was started by this script/);
  assert.equal(stdout, "");
  assert.deepEqual(files, ["kept.txt"]);
});

test("an unknown action names the ones there are", (t) => {
  const { status, stderr } = onForeignFolder(t, "open");
  assert.equal(status, 1);
  assert.match(stderr, /start \| say \| text \| click \| screen \| send \| stop/);
});
