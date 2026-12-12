import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

import { ciChecks, missingSteps, STEPS } from "./local-ci.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
const WORKFLOW = join(HERE, "..", "workflows", "ci.yml");

test("every check script runs in the local CI", () => {
  const scripts = readdirSync(HERE)
    .filter((name) => /^check-.*\.mjs$/.test(name) && !name.endsWith(".test.mjs"))
    .map((name) => ["node", `.github/scripts/${name}`]);
  assert.ok(scripts.length > 0);
  assert.deepEqual(missingSteps(scripts, STEPS), []);
});

test("every script check and script test of the CI workflow runs in the local CI", () => {
  const commands = ciChecks(readFileSync(WORKFLOW, "utf8"));
  assert.ok(commands.length > 0);
  assert.deepEqual(missingSteps(commands, STEPS), []);
});

test("a CI check the local CI lacks is reported", () => {
  const workflow = [
    "      - run: node .github/scripts/check-a.mjs",
    '        run: node --test ".github/scripts/**/*.test.mjs"',
    "        run: node .github/scripts/plugins-bundle.mjs packages",
  ].join("\n");
  const commands = ciChecks(workflow);
  assert.deepEqual(commands, [
    ["node", ".github/scripts/check-a.mjs"],
    ["node", "--test", ".github/scripts/**/*.test.mjs"],
  ]);
  const steps = [{ name: "tests", cmd: ["node", "--test", ".github/scripts/**/*.test.mjs"] }];
  assert.deepEqual(missingSteps(commands, steps), [["node", ".github/scripts/check-a.mjs"]]);
});
