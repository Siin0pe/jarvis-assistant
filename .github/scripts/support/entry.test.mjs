import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readdirSync, readFileSync, rmSync, symlinkSync, unlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

import { isEntry } from "./entry.mjs";

const SUPPORT = dirname(fileURLToPath(import.meta.url));
const SCRIPTS = dirname(SUPPORT);

test("a check started through a linked folder runs", (t) => {
  const folder = mkdtempSync(join(tmpdir(), "jarvis-entry-"));
  const link = join(folder, "scripts");
  // A junction on Windows, which needs no right; a symbolic link elsewhere.
  symlinkSync(SCRIPTS, link, "junction");
  t.after(() => {
    // The link alone, never what it leads to.
    unlinkSync(link);
    rmSync(folder, { recursive: true });
  });
  const run = (script) => spawnSync(process.execPath, [script], { cwd: join(SCRIPTS, "../.."), encoding: "utf8" });

  const direct = run(join(SCRIPTS, "check-adr.mjs"));
  const linked = run(join(link, "check-adr.mjs"));

  assert.notEqual(direct.stdout + direct.stderr, "");
  assert.deepEqual([linked.status, linked.stdout, linked.stderr], [direct.status, direct.stdout, direct.stderr]);
});

test("a module that is imported is not the entry", (t) => {
  const folder = mkdtempSync(join(tmpdir(), "jarvis-entry-"));
  t.after(() => rmSync(folder, { recursive: true }));
  const entry = new URL("./entry.mjs", import.meta.url).href;
  writeFileSync(join(folder, "imported.mjs"), `import { isEntry } from "${entry}";\nconsole.log(isEntry(import.meta.url));\n`);
  writeFileSync(join(folder, "main.mjs"), `import "./imported.mjs";\nimport { isEntry } from "${entry}";\nconsole.log(isEntry(import.meta.url));\n`);

  const result = spawnSync(process.execPath, [join(folder, "main.mjs")], { encoding: "utf8" });

  assert.equal(result.stdout, "false\ntrue\n", result.stderr);
  assert.equal(isEntry(new URL("./entry.mjs", import.meta.url).href), false);
});

test("no script compares the entry by itself", () => {
  const own = readdirSync(SCRIPTS, { recursive: true })
    .filter((path) => path.endsWith(".mjs") && !path.startsWith("support"))
    .filter((path) => /process\.argv\[1\]/.test(readFileSync(join(SCRIPTS, path), "utf8")));
  assert.deepEqual(own, []);
});
