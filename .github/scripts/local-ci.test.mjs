import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

import { ciChecks, missingSteps, needsShell, STEPS, voiceModelFilters } from "./local-ci.mjs";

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

test("the local CI runs the voice model tests with the same filter as the CI workflow", () => {
  const filters = voiceModelFilters(readFileSync(WORKFLOW, "utf8"));
  assert.ok(filters.length >= 2, "expected voice model filters in both Windows and Linux jobs");
  const testsIndex = STEPS.findIndex(({ name }) => name === "tests");
  const voiceIndex = STEPS.findIndex(({ name }) => name === "voice model tests");
  assert.equal(voiceIndex, testsIndex + 1, "voice model tests run right after tests to reuse the build");
  const step = STEPS[voiceIndex];
  const filterFlag = step.cmd.indexOf("-E");
  assert.ok(filterFlag > 0, "expected -E filter on voice model tests");
  const localFilter = step.cmd[filterFlag + 1];
  for (const ciFilter of filters) {
    assert.equal(localFilter, ciFilter);
  }
  assert.match(step.install ?? "", /node \.github\/scripts\/sherpa-onnx\.mjs/);
});

test("the local CI builds the HUD with npm run build", () => {
  const hudTestsIndex = STEPS.findIndex(({ name }) => name === "HUD capture bench list");
  const buildIndex = STEPS.findIndex(({ cmd }) => cmd.join(" ") === "npm run build");
  assert.ok(buildIndex > hudTestsIndex, "HUD build runs after the HUD tests");
  assert.match(readFileSync(WORKFLOW, "utf8"), /^\s*run:\s*npm run build\s*$/m);
});

test("Windows uses a shell only for npm, keeping cargo and node arguments intact", () => {
  assert.equal(needsShell("npm", "win32"), true);
  assert.equal(needsShell("cargo", "win32"), false);
  assert.equal(needsShell("node", "win32"), false);
  assert.equal(needsShell("npm", "linux"), false);
  assert.equal(needsShell("npm", "darwin"), false);

  const voice = STEPS.find(({ name }) => name === "voice model tests");
  assert.equal(needsShell(voice.cmd[0], "win32"), false);

  // Every step spawned through a Windows shell must have shell-safe arguments.
  for (const { name, cmd } of STEPS) {
    if (!needsShell(cmd[0], "win32")) continue;
    for (const arg of cmd.slice(1)) {
      assert.doesNotMatch(arg, /[\s&|<>^()%!"]/, `${name}: shell-unsafe arg ${JSON.stringify(arg)}`);
    }
  }
});
