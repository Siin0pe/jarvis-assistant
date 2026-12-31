import assert from "node:assert/strict";
import { createHash, generateKeyPairSync, randomBytes, sign } from "node:crypto";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";

import {
  SYSTEMS,
  buildList,
  contentDigest,
  latestSignedList,
  manifestEntry,
  packageFiles,
  sha256,
} from "./plugins-bundle/catalogue.mjs";
import { verifySignature } from "./plugins-bundle/minisign.mjs";
import { manifestNeeds } from "./plugins-bundle/plan.mjs";
import { listedPlugins, packagesIn, verifyFolder } from "./plugins-release.mjs";

/** A throwaway key, made for one test, written as `tauri signer` writes its own. */
function throwawayKey() {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  const id = randomBytes(8);
  const wrap = (lines) => Buffer.from(`${lines.join("\n")}\n`).toString("base64");
  const raw = Buffer.from(publicKey.export({ format: "jwk" }).x, "base64url");
  return {
    publicKey: wrap(["untrusted comment: test key", Buffer.concat([Buffer.from("Ed"), id, raw]).toString("base64")]),
    sign(data) {
      const signature = sign(null, createHash("blake2b512").update(data).digest(), privateKey);
      const comment = "timestamp:0\tfile:plugins.json";
      return wrap([
        "untrusted comment: test signature",
        Buffer.concat([Buffer.from("ED"), id, signature]).toString("base64"),
        `trusted comment: ${comment}`,
        sign(null, Buffer.concat([signature, Buffer.from(comment)]), privateKey).toString("base64"),
      ]);
    },
  };
}

const MANIFEST = {
  id: "jarvis.notes",
  name: "Notes",
  description: "Garde des notes.",
  version: "1.0.0",
  api: "1",
  permissions: ["files"],
  hosts: [],
  requires: [],
};

const NOTES = {
  folder: "notes",
  manifest: MANIFEST,
  programs: ["jarvis-notes"],
  skills: "skills",
  window: null,
  sources: ["jarvis-plugin.toml", "skills/a.md", "src/main.rs"],
  digest: "digest-1",
};

const FILES = {
  "windows-x86_64": ["jarvis-plugin.toml", "jarvis-notes.exe", "skills/a.md"],
  "linux-x86_64": ["jarvis-plugin.toml", "jarvis-notes", "skills/a.md"],
};

const entries = (archive) => FILES[SYSTEMS.find((system) => archive.endsWith(`${system}.zip`))];

const name = (version, system) => `notes-${version}-${system}.zip`;

function build(plugins, previous, packages, extra = {}) {
  return buildList({ plugins, packages, previous, withdrawn: [], systems: SYSTEMS, repo: "o/r", ...extra });
}

const built = (version) =>
  new Map(SYSTEMS.map((system) => [name(version, system), { size: system.length, sha256: sha256(system) }]));

/** A signed list of `NOTES` with its two packages, in a folder of its own. */
async function published(run) {
  const folder = await mkdtemp(join(tmpdir(), "plugins-release-"));
  try {
    for (const system of SYSTEMS) await writeFile(join(folder, name("1.0.0", system)), `package ${system}`);
    const { list } = build([NOTES], null, await packagesIn(folder));
    const key = throwawayKey();
    const bytes = JSON.stringify(list);
    await writeFile(join(folder, "plugins.json"), bytes);
    await writeFile(join(folder, "plugins.json.sig"), key.sign(bytes));
    const verify = (more = {}) =>
      verifyFolder(folder, { plugins: [NOTES], publicKey: key.publicKey, entries, ...more });
    return await run({ folder, list, key, verify });
  } finally {
    await rm(folder, { recursive: true, force: true });
  }
}

test("a signed list with its packages passes", async () => {
  await published(async ({ list, verify }) => {
    assert.deepEqual(await verify(), []);
    assert.equal(list.number, 1);
    assert.equal(list.plugins[0].packages[0].url, `https://github.com/o/r/releases/download/plugins/${name("1.0.0", SYSTEMS[0])}`);
    assert.deepEqual(list.plugins[0].permissions, ["files"]);
  });
});

test("a modified package is detected", async () => {
  await published(async ({ folder, verify }) => {
    await writeFile(join(folder, name("1.0.0", "linux-x86_64")), "package linux-x86_6!");
    assert.deepEqual(await verify(), [`the package ${name("1.0.0", "linux-x86_64")} is not the one the list signs`]);
  });
});

test("a missing package is detected", async () => {
  await published(async ({ folder, verify }) => {
    await rm(join(folder, name("1.0.0", "windows-x86_64")));
    assert.deepEqual(await verify(), [`the package ${name("1.0.0", "windows-x86_64")} is missing`]);
  });
});

test("a file missing from a package, or added to it, is detected", async () => {
  await published(async ({ verify }) => {
    const problems = await verify({
      entries: (archive) => [...entries(archive).filter((path) => path !== "skills/a.md"), "evil"],
    });
    assert.ok(problems.includes(`${name("1.0.0", "linux-x86_64")} lacks skills/a.md`));
    assert.ok(problems.includes(`${name("1.0.0", "linux-x86_64")} holds evil, which is not the plugin's`));
  });
});

test("a plugin or a package absent from the list is detected", async () => {
  await published(async ({ folder, verify }) => {
    const other = { ...NOTES, folder: "other", manifest: { ...MANIFEST, id: "jarvis.other" } };
    await writeFile(join(folder, "other-1.0.0-linux-x86_64.zip"), "unlisted");
    const problems = await verify({ plugins: [NOTES, other] });
    assert.ok(problems.includes("jarvis.other is not in the list"), problems.join("\n"));
    assert.ok(problems.includes("the package other-1.0.0-linux-x86_64.zip is not in the list"), problems.join("\n"));
  });
});

test("a list changed after its signature, or signed by another key, is refused", async () => {
  await published(async ({ folder, verify, key }) => {
    await assert.rejects(verify({ publicKey: throwawayKey().publicKey }), /another key|does not match/);
    const bytes = await readFile(join(folder, "plugins.json"), "utf8");
    await writeFile(join(folder, "plugins.json"), bytes.replace('"files"', '"mail"'));
    await assert.rejects(verify(), /does not match/);
    assert.doesNotThrow(() => verifySignature(bytes, key.sign(bytes), key.publicKey));
  });
});

test("a content change without a new version fails", () => {
  const { list } = build([NOTES], null, built("1.0.0"));
  const changed = { ...NOTES, digest: "digest-2" };
  assert.throws(() => build([changed], list, built("1.0.0")), /changed but its version is still 1\.0\.0/);
  const raised = { ...changed, manifest: { ...MANIFEST, version: "1.0.1" } };
  const next = build([raised], list, built("1.0.1"));
  assert.equal(next.list.number, 2);
  assert.deepEqual(next.added, SYSTEMS.map((system) => name("1.0.1", system)));
  assert.throws(() => build([NOTES], next.list, built("1.0.0")), /older than the published 1\.0\.1/);
});

test("an unchanged version keeps the packages already published", () => {
  const first = build([NOTES], null, built("1.0.0"));
  const rebuilt = new Map(SYSTEMS.map((system) => [name("1.0.0", system), { size: 1, sha256: "other" }]));
  const next = build([NOTES], first.list, rebuilt);
  assert.deepEqual(next.added, []);
  assert.deepEqual(next.list.plugins, first.list.plugins);
  assert.equal(next.list.number, 2);
});

test("a withdrawn version stays withdrawn and cannot be listed", () => {
  const gone = [{ id: "jarvis.notes", version: "0.9.0" }];
  const { list } = build([NOTES], null, built("1.0.0"), { withdrawn: gone });
  assert.deepEqual(build([NOTES], list, built("1.0.0")).list.withdrawn, gone);
  assert.throws(
    () => build([NOTES], null, built("1.0.0"), { withdrawn: [{ id: "jarvis.notes", version: "1.0.0" }] }),
    /is withdrawn/,
  );
});

test("a plugin that left the list and came back keeps its published versions", () => {
  const other = { ...NOTES, folder: "other", manifest: { ...MANIFEST, id: "jarvis.other" } };
  const both = new Map([...built("1.0.0"), ...SYSTEMS.map((system) => [`other-1.0.0-${system}.zip`, { size: 1, sha256: "o" }])]);
  const first = build([NOTES, other], null, both).list;
  const without = build([other], first, both).list;
  assert.deepEqual(without.retired.map((plugin) => plugin.id), ["jarvis.notes"]);
  assert.throws(() => build([{ ...NOTES, digest: "digest-2" }, other], without, both), /still 1\.0\.0/);
  const older = { ...NOTES, manifest: { ...MANIFEST, version: "0.9.0" } };
  assert.throws(() => build([older, other], without, built("0.9.0")), /older than the published 1\.0\.0/);
  const back = build([NOTES, other], without, both);
  assert.deepEqual(back.added, []);
  assert.deepEqual(back.list.retired, []);
});

test("a folder and an id published together stay together", () => {
  const { list } = build([NOTES], null, built("1.0.0"));
  const renamed = { ...NOTES, manifest: { ...MANIFEST, id: "jarvis.memos" } };
  const moved = { ...NOTES, folder: "memos" };
  for (const wrong of [renamed, moved]) {
    assert.throws(() => build([wrong], list, built("1.0.0")), /keep its folder and its id together/);
  }
});

test("a withdrawal of a version never published fails", () => {
  for (const wrong of [{ id: "jarvis.note", version: "1.0.0" }, { id: "jarvis.notes", version: "2.0.0" }]) {
    assert.throws(() => build([NOTES], null, built("1.0.0"), { withdrawn: [wrong] }), /never published/);
  }
});

test("a version written another way fails, and 0.0.0 is a first version like any", () => {
  const wrong = [{ id: "jarvis.notes", version: "1.0.00" }];
  assert.throws(() => build([NOTES], null, built("1.0.0"), { withdrawn: wrong }), /is not x\.y\.z/);
  const first = { ...NOTES, manifest: { ...MANIFEST, version: "0.0.0" } };
  assert.equal(build([first], null, built("0.0.0")).added.length, SYSTEMS.length);
});

test("the list names the commit it is made from", () => {
  assert.equal(build([NOTES], null, built("1.0.0"), { commit: "abc" }).list.commit, "abc");
});

test("a list is checked against the published one", async () => {
  await published(async ({ folder, list, key, verify }) => {
    assert.deepEqual(await verify({ previous: { ...list, number: 0 } }), []);
    assert.deepEqual(await verify({ previous: list }), ["the list's number 1 does not go up"]);
    // A second publication of the same versions holds no package.
    const next = JSON.stringify(build([NOTES], list, built("1.0.0")).list);
    await writeFile(join(folder, "plugins.json"), next);
    await writeFile(join(folder, "plugins.json.sig"), key.sign(next));
    for (const system of SYSTEMS) await rm(join(folder, name("1.0.0", system)));
    assert.deepEqual(await verify({ previous: list }), []);
    assert.equal((await verify()).length, SYSTEMS.length);
  });
});

test("a changed trusted comment is refused", () => {
  const key = throwawayKey();
  const text = Buffer.from(key.sign("list"), "base64").toString("utf8").replace("timestamp:0", "timestamp:1");
  const changed = Buffer.from(text).toString("base64");
  assert.throws(() => verifySignature("list", changed, key.publicKey), /does not match/);
});

test("the list to follow is the highest one that has its signature", () => {
  const assets = ["plugins.json", "plugins-9.json", "plugins-9.json.sig", "plugins-10.json", "plugins-10.json.sig", "plugins-11.json"];
  assert.equal(latestSignedList(assets), "plugins-10.json");
  assert.equal(latestSignedList(["plugins-1.json.sig"]), null);
  assert.throws(() => latestSignedList(["plugins.json", "plugins.json.sig"]), /put them back/);
});

test("a system with no package fails the list", () => {
  const packages = built("1.0.0");
  packages.delete(name("1.0.0", "linux-x86_64"));
  assert.throws(() => build([NOTES], null, packages), /linux-x86_64\.zip is missing/);
});

test("the content digest ignores tests and README, not the rest", () => {
  const file = (path, text) => ({ path, bytes: Buffer.from(text) });
  const base = [file("src/main.rs", "a"), file("jarvis-plugin.toml", "m")];
  assert.equal(contentDigest(base), contentDigest([...base.toReversed(), file("tests/t.rs", "t"), file("README.md", "r")]));
  assert.notEqual(contentDigest(base), contentDigest([file("src/main.rs", "b"), base[1]]));
});

test("a package holds the manifest, the programs, the skills and the window", () => {
  const plugin = { folder: "notes", programs: ["jarvis-notes"], skills: null, window: "window" };
  assert.deepEqual(packageFiles(plugin, "windows-x86_64", ["window/index.html", "src/main.rs"]), [
    "jarvis-plugin.toml",
    "jarvis-notes.exe",
    "window/index.html",
  ]);
});

test("a package holds the plugin's icon, and a missing one fails", () => {
  const plugin = { folder: "notes", programs: [], skills: null, icon: "icon.svg" };
  assert.deepEqual(packageFiles(plugin, "linux-x86_64", ["icon.svg", "src/main.rs"]), ["jarvis-plugin.toml", "icon.svg"]);
  assert.throws(() => packageFiles(plugin, "linux-x86_64", ["src/main.rs"]), /icon\.svg, which is not there/);
});

test("a folder written with ./ or a trailing slash is packaged, an empty one fails", () => {
  const needs = manifestNeeds('skills = "./skills/"\npage = "./window/index.html"');
  assert.deepEqual([needs.skills, needs.window], ["skills", "window"]);
  const plugin = { folder: "notes", programs: [], skills: "skills", window: null };
  assert.throws(() => packageFiles(plugin, "linux-x86_64", ["src/main.rs"]), /holds no file/);
});

test("a manifest the list cannot read fails", () => {
  const manifest = ['[plugin]', 'id = "a"', 'name = "A « b »" # c', 'description = "d"', 'version = "1.0.0"', 'api = "1"'];
  assert.equal(manifestEntry(manifest.join("\n")).name, "A « b »");
  const tables = manifest.join("\n").replace('description = "d"', 'description = { en = "D, \\"d\\"", fr = "é" }');
  assert.equal(manifestEntry(tables).description, 'D, "d"');
  assert.throws(() => manifestEntry(manifest.slice(0, 5).join("\n")), /api/);
  assert.throws(() => manifestEntry([...manifest, "permissions = [", '"files"]'].join("\n")), /not a key on one line/);
  assert.throws(() => manifestEntry([...manifest, '"permissions" = ["files"]'].join("\n")), /not a key on one line/);
  assert.equal(manifestEntry([...manifest, "[[settings]] # a key", 'name = "other"'].join("\n")).name, "A « b »");
});

test("every packaged plugin's manifest is read", async () => {
  const plugins = await listedPlugins();
  const study = plugins.find((plugin) => plugin.folder === "study");
  assert.deepEqual(study.manifest.requires, ["jarvis.office"]);
  assert.ok(plugins.every((plugin) => /^\d+\.\d+\.\d+$/.test(plugin.manifest.version)));
  for (const plugin of plugins.filter(({ window }) => window !== null)) {
    assert.ok(plugin.sources.includes(`${plugin.window}/jarvis-window.js`), plugin.folder);
  }
});

test("publishing the plugins never moves the application's update files", async () => {
  const workflow = async (file) => readFile(new URL(`../workflows/${file}`, import.meta.url), "utf8");
  const plugins = await workflow("plugins-release.yml");
  assert.doesNotMatch(plugins, /latest(-beta)?\.json|gh release \w+ beta\b/);
  // The token reaches the steps that call GitHub only, never `npm ci`.
  assert.doesNotMatch(plugins, /^ {4}env:\n(?: {6}.*\n)*? {6}GH_TOKEN/m);
  assert.match(plugins, /gh release create plugins .*--prerelease --latest=false/);
  assert.deepEqual([...new Set([...plugins.matchAll(/gh release (?:create|upload) (\S+)/g)].map((match) => match[1]))], ["plugins"]);
  assert.match(plugins, /tags: \["plugins-v\*"\]/);
  // A tag older than the published list stops before anything is uploaded.
  const publish = plugins.slice(plugins.indexOf("\n  publish:"), plugins.indexOf("- name: Publish to the plugins Release"));
  assert.match(publish, /fetch-depth: 0/);
  assert.match(publish, /--commit "\$GITHUB_SHA"/);
  assert.match(publish, /if ! git merge-base --is-ancestor "\$published" "\$GITHUB_SHA"; then\n.*\n +exit 1/);
  assert.match(await workflow("release.yml"), /tags: \["v\*"\]/);
});
