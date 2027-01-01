import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { mkdir, mkdtemp, readFile, readdir, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";

import { HELD, PLUGINS, SHIPPED, filesUnder, packageArguments, shippedPlugins, stage } from "./plugins-bundle.mjs";
import { OFFERED } from "./plugins-bundle/shipped.mjs";
import { manifestIdentity, manifestNeeds, missingFrom, stagingPlan, unshippedRequirements, withPlugins } from "./plugins-bundle/plan.mjs";
import { WINDOW_SCRIPT } from "./plugins-bundle/window-script.mjs";

const WINDOWS = "x86_64-pc-windows-msvc";
const LINUX = "x86_64-unknown-linux-gnu";

async function temp(run) {
  const folder = await mkdtemp(join(tmpdir(), "plugins-bundle-"));
  try {
    return await run(folder);
  } finally {
    await rm(folder, { recursive: true, force: true });
  }
}

test("every folder of plugins/ is shipped, offered or held back, with a reason", async () => {
  const folders = (await readdir(PLUGINS, { withFileTypes: true }))
    .filter((entry) => entry.isDirectory())
    .map((entry) => entry.name)
    .sort();
  // A folder in two lists is twice in `decided`, so it fails here too.
  const decided = [...SHIPPED, ...OFFERED, ...Object.keys(HELD)].sort();
  assert.deepEqual(decided, folders, "a new plugin is shipped, offered or held by a decision, never by omission");
  for (const reason of Object.values(HELD)) {
    assert.ok(reason.length > 0);
  }
});

test("the Windows installer empties the plugins' folder before it copies this version's", async () => {
  // An update copies over the earlier version's files and deletes none: a
  // plugin folder that version shipped would otherwise be read at the next start.
  const tauri = join(PLUGINS, "..", "crates", "jarvis-shell", "src-tauri");
  const config = JSON.parse(await readFile(join(tauri, "tauri.conf.json"), "utf8"));
  const hooks = config.bundle.windows.nsis.installerHooks;
  assert.equal(typeof hooks, "string");
  const script = await readFile(join(tauri, hooks), "utf8");
  const preinstall = /!macro NSIS_HOOK_PREINSTALL\b([\s\S]*?)!macroend/.exec(script);
  assert.ok(preinstall, "the hook runs before the files are copied");
  assert.match(preinstall[1], /^\s*RMDir \/r "\$INSTDIR\\plugins"\s*$/m);
});

test("the test plugin is never shipped (ADR-0237)", () => {
  assert.ok(!SHIPPED.includes("echo"));
});

test("the plugins the recipe on a clean machine tries are shipped", () => {
  for (const folder of ["reminders", "websearch", "files"]) {
    assert.ok(SHIPPED.includes(folder), folder);
  }
});

test("each shipped program is the binary of a package of the same name", async () => {
  // `cargo build -p <program>` builds it: the package and its binary agree.
  for (const plugin of await shippedPlugins()) {
    for (const program of plugin.programs) {
      const cargo = await readFile(join(PLUGINS, plugin.folder, "Cargo.toml"), "utf8");
      assert.match(cargo, new RegExp(`\\[package\\]\\s*\\nname = "${program}"`), plugin.folder);
      assert.match(cargo, new RegExp(`\\[\\[bin\\]\\]\\s*\\nname = "${program}"`), plugin.folder);
    }
  }
  assert.deepEqual(packageArguments([{ programs: ["a"] }, { programs: ["b", "c"] }]), ["-p", "a", "-p", "b", "-p", "c"]);
});

test("a manifest names its programs and its skills folder", () => {
  const manifest = [
    "# a comment: bin = \"not-this\"",
    "[plugin]",
    'id = "jarvis.x"',
    "[engine]",
    'mcp = [{ name = "x", bin = "jarvis-x" }, { name = "y", bin = "jarvis-y" }]',
    'skills = "skills"',
    'tools = [{ name = "x.do", label = { en = "Do", fr = "Faire" } }]',
  ].join("\n");
  assert.deepEqual(manifestNeeds(manifest), { programs: ["jarvis-x", "jarvis-y"], skills: "skills", window: null });
  assert.deepEqual(manifestNeeds('mcp = [{ name = "x", bin = "jarvis-x" }]'), {
    programs: ["jarvis-x"],
    skills: null,
    window: null,
  });
});

test("a manifest value it cannot read fails rather than being skipped", () => {
  assert.throws(() => manifestNeeds("mcp = [{ name = \"x\", bin = 'jarvis-x' }]"), /not a plain string/);
  assert.throws(() => manifestNeeds('mcp = [{ name = "x", bin = "../evil" }]'), /bare name/);
  assert.throws(() => manifestNeeds('mcp = [{ name = "x", bin = "jarvis-x.exe" }]'), /bare name/);
});

test("a manifest names the folder of its window's page", () => {
  const manifest = '[front.window]\npage = "window/index.html"\n[engine]\nmcp = [{ name = "x", bin = "jarvis-x" }]';
  assert.equal(manifestNeeds(manifest).window, "window");
  assert.throws(() => manifestNeeds('page = "index.html"'), /in a folder/);
  assert.throws(() => manifestNeeds('page = "../index.html"'), /in a folder/);
});

test("a window's folder is staged and checked in the installer", () => {
  const plugins = [{ folder: "notes", programs: ["jarvis-notes"], skills: null, window: "window" }];
  assert.deepEqual(stagingPlan(plugins, WINDOWS).folders[1], {
    source: "notes/window",
    destination: "resources/plugins/notes/window",
  });
  assert.deepEqual(missingFrom(["jarvis-notes.exe", "plugins/notes/jarvis-plugin.toml"], plugins, "nsis"), [
    "plugins/notes/window/",
  ]);
  assert.deepEqual(
    missingFrom(["jarvis-notes.exe", "plugins/notes/jarvis-plugin.toml", "plugins/notes/window/index.html"], plugins, "nsis"),
    [],
  );
});

test("the plan names each program as a sidecar and each folder as a resource", () => {
  const plugins = [{ folder: "notes", programs: ["jarvis-notes"], skills: "skills" }];
  assert.deepEqual(stagingPlan(plugins, WINDOWS), {
    programs: [{ program: "jarvis-notes", destination: `binaries/jarvis-notes-${WINDOWS}.exe` }],
    folders: [
      { source: "notes/jarvis-plugin.toml", destination: "resources/plugins/notes/jarvis-plugin.toml" },
      { source: "notes/skills", destination: "resources/plugins/notes/skills" },
    ],
    externalBin: ["binaries/jarvis-notes"],
    resources: {
      "resources/plugins/notes/jarvis-plugin.toml": "plugins/notes/jarvis-plugin.toml",
      "resources/plugins/notes/skills": "plugins/notes/skills",
    },
  });
  assert.equal(stagingPlan(plugins, LINUX).programs[0].destination, `binaries/jarvis-notes-${LINUX}`);
});

test("the plugins are added to the release's configuration, the model server kept", () => {
  const config = {
    bundle: {
      targets: ["nsis"],
      externalBin: ["binaries/llama-server"],
      resources: { "resources/llama-server/a.dll": "a.dll" },
    },
    plugins: { updater: { pubkey: "key" } },
  };
  const bundle = {
    externalBin: ["binaries/jarvis-notes"],
    resources: { "resources/plugins/notes/jarvis-plugin.toml": "plugins/notes/jarvis-plugin.toml" },
  };
  assert.deepEqual(withPlugins(config, bundle), {
    bundle: {
      targets: ["nsis"],
      externalBin: ["binaries/llama-server", "binaries/jarvis-notes"],
      resources: {
        "resources/llama-server/a.dll": "a.dll",
        "resources/plugins/notes/jarvis-plugin.toml": "plugins/notes/jarvis-plugin.toml",
      },
    },
    plugins: { updater: { pubkey: "key" } },
  });
  assert.deepEqual(withPlugins({}, bundle).bundle.externalBin, ["binaries/jarvis-notes"]);
});

test("staging copies the built programs and the folders, never the sources", async () => {
  await temp(async (folder) => {
    const root = join(folder, "plugins");
    await mkdir(join(root, "notes", "skills"), { recursive: true });
    await mkdir(join(root, "notes", "src"), { recursive: true });
    await writeFile(join(root, "notes", "jarvis-plugin.toml"), 'mcp = [{ name = "n", bin = "jarvis-notes" }]\nskills = "skills"\n');
    await writeFile(join(root, "notes", "skills", "SKILL.md"), "skill");
    await writeFile(join(root, "notes", "src", "main.rs"), "fn main() {}");
    const release = join(folder, "release");
    await mkdir(release);
    await writeFile(join(release, "jarvis-notes.exe"), "program");
    const tauriFolder = join(folder, "src-tauri");
    const plugins = await shippedPlugins(root, ["notes"]);
    const bundle = await stage(plugins, { root, release, tauriFolder, triple: WINDOWS });
    assert.deepEqual((await filesUnder(tauriFolder)).sort(), [
      `binaries/jarvis-notes-${WINDOWS}.exe`,
      "resources/plugins/notes/jarvis-plugin.toml",
      "resources/plugins/notes/skills/SKILL.md",
    ]);
    assert.deepEqual(bundle.externalBin, ["binaries/jarvis-notes"]);
  });
});

test("a window's folder receives the one script from the source, and staging carries it", async () => {
  await temp(async (folder) => {
    const root = join(folder, "plugins");
    await mkdir(join(root, "notes", "window"), { recursive: true });
    await mkdir(join(root, "echo"), { recursive: true });
    await writeFile(join(root, "notes", "jarvis-plugin.toml"), '[front.window]\npage = "window/index.html"\n[engine]\nmcp = [{ name = "n", bin = "jarvis-notes" }]\n');
    await writeFile(join(root, "notes", "window", "index.html"), "<p>notes</p>");
    await writeFile(join(root, "echo", "jarvis-plugin.toml"), 'mcp = [{ name = "e", bin = "jarvis-echo" }]\n');
    const copy = join(root, "notes", "window", "jarvis-window.js");
    assert.ok(!existsSync(copy), "no copy before staging");
    const release = join(folder, "release");
    await mkdir(release);
    await writeFile(join(release, "jarvis-notes.exe"), "program");
    const tauriFolder = join(folder, "src-tauri");
    const plugins = await shippedPlugins(root, ["notes"]);
    await stage(plugins, { root, release, tauriFolder, triple: WINDOWS });
    const source = await readFile(WINDOW_SCRIPT);
    assert.deepEqual(await readFile(copy), source);
    assert.deepEqual(await readFile(join(tauriFolder, "resources/plugins/notes/window/jarvis-window.js")), source);
    assert.ok(!existsSync(join(root, "echo", "jarvis-window.js")));
  });
});

test("a window with catalogues receives what reads them, and staging carries the catalogues", async () => {
  await temp(async (folder) => {
    const root = join(folder, "plugins");
    await mkdir(join(root, "notes", "window"), { recursive: true });
    await mkdir(join(root, "notes", "texts"), { recursive: true });
    await writeFile(join(root, "notes", "jarvis-plugin.toml"), '[front.window]\npage = "window/index.html"\n[engine]\nmcp = [{ name = "n", bin = "jarvis-notes" }]\n');
    await writeFile(join(root, "notes", "texts", "en.ftl"), "hi = Hello");
    const release = join(folder, "release");
    await mkdir(release);
    await writeFile(join(release, "jarvis-notes.exe"), "program");
    const tauriFolder = join(folder, "src-tauri");
    const plugins = await shippedPlugins(root, ["notes"]);
    await stage(plugins, { root, release, tauriFolder, triple: WINDOWS });
    const window = join(tauriFolder, "resources/plugins/notes/window");
    assert.equal(await readFile(join(window, "texts.js"), "utf8"), 'export default {"en":"hi = Hello"};\n');
    assert.match(await readFile(join(window, "jarvis-texts.js"), "utf8"), /from "\.\/fluent\/index\.js"/);
    assert.ok(existsSync(join(window, "fluent", "bundle.js")));
    assert.ok(existsSync(join(tauriFolder, "resources/plugins/notes/texts/en.ftl")));
  });
});

test("staging fails when a program was not built", async () => {
  await temp(async (folder) => {
    const root = join(folder, "plugins");
    await mkdir(join(root, "notes"), { recursive: true });
    await writeFile(join(root, "notes", "jarvis-plugin.toml"), 'mcp = [{ name = "n", bin = "jarvis-notes" }]\n');
    const plugins = await shippedPlugins(root, ["notes"]);
    await assert.rejects(
      stage(plugins, { root, release: join(folder, "release"), tauriFolder: join(folder, "t"), triple: LINUX }),
      /jarvis-notes is missing/,
    );
    assert.ok(!existsSync(join(folder, "t", "resources")));
  });
});

test("a manifest names its id and the plugins it requires, in its [plugin] section only", () => {
  const manifest = [
    "[plugin]",
    'id = "jarvis.study"',
    'requires = ["jarvis.office", "jarvis.files"] # a comment',
    "[[settings]]",
    'key = "not-this"',
  ].join("\n");
  assert.deepEqual(manifestIdentity(manifest), { id: "jarvis.study", requires: ["jarvis.office", "jarvis.files"], icon: null });
  assert.deepEqual(manifestIdentity('[plugin]\nid = "jarvis.x"\nrequires = []'), { id: "jarvis.x", requires: [], icon: null });
  assert.deepEqual(manifestIdentity('mcp = [{ name = "x", bin = "jarvis-x" }]'), { id: null, requires: [], icon: null });
  assert.throws(() => manifestIdentity('[plugin]\nrequires = ["jarvis.office",'), /one line/);
  assert.throws(() => manifestIdentity("[plugin]\nrequires = ['jarvis.office']"), /plain strings/);
});

test("a plugin that requires one not shipped is named", () => {
  const plugins = [
    { folder: "study", id: "jarvis.study", requires: ["jarvis.office"] },
    { folder: "mail", id: "jarvis.mail", requires: [] },
  ];
  assert.deepEqual(unshippedRequirements(plugins), ["plugins/study needs jarvis.office, which is not shipped"]);
  assert.deepEqual(unshippedRequirements([...plugins, { folder: "office", id: "jarvis.office", requires: [] }]), []);
});

test("staging refuses a shipped plugin whose requirement is not shipped", async () => {
  await temp(async (folder) => {
    await mkdir(join(folder, "study"));
    await writeFile(
      join(folder, "study", "jarvis-plugin.toml"),
      '[plugin]\nid = "jarvis.study"\nrequires = ["jarvis.office"]\n[engine]\nmcp = [{ name = "s", bin = "jarvis-study" }]\n',
    );
    await assert.rejects(shippedPlugins(folder, ["study"]), /needs jarvis\.office, which is not shipped/);
  });
});

test("every plugin a shipped plugin requires is shipped", async () => {
  const plugins = await shippedPlugins();
  assert.ok(plugins.some((plugin) => plugin.requires.length > 0), "a shipped plugin requires another");
});

test("a shipped folder with no manifest fails", async () => {
  await temp(async (folder) => {
    await mkdir(join(folder, "notes"));
    await assert.rejects(shippedPlugins(folder, ["notes"]), /ENOENT/);
  });
});

const NOTES = [{ folder: "notes", programs: ["jarvis-notes"], skills: null }];

test("an NSIS installer holding the plugin passes, whatever prefix the listing puts", () => {
  for (const prefix of ["", "$INSTDIR/", "$INSTDIR\\"]) {
    const entries = [`${prefix}Jarvis.exe`, `${prefix}jarvis-notes.exe`, `${prefix}plugins\\notes\\jarvis-plugin.toml`];
    assert.deepEqual(missingFrom(entries, NOTES, "nsis"), [], prefix);
  }
});

test("an installer that lacks a program or a manifest fails, naming it", () => {
  assert.deepEqual(missingFrom(["$INSTDIR/Jarvis.exe", "$INSTDIR/jarvis-notes.exe"], NOTES, "nsis"), [
    "plugins/notes/jarvis-plugin.toml",
  ]);
  assert.deepEqual(missingFrom(["Jarvis.exe", "plugins/notes/jarvis-plugin.toml"], NOTES, "nsis"), [
    "jarvis-notes.exe",
  ]);
  // An installer with no plugin at all.
  assert.equal(missingFrom(["$INSTDIR/Jarvis.exe"], NOTES, "nsis").length, 2);
});

test("a manifest outside the installation's plugins folder does not count", () => {
  const entries = ["$INSTDIR/jarvis-notes.exe", "$PLUGINSDIR/plugins/notes/jarvis-plugin.toml"];
  assert.deepEqual(missingFrom(entries, NOTES, "nsis"), ["plugins/notes/jarvis-plugin.toml"]);
});

test("an AppImage holds the programs in usr/bin and the folders in usr/lib/Jarvis", () => {
  const plugins = [{ folder: "notes", programs: ["jarvis-notes"], skills: "skills" }];
  const entries = ["usr/bin/jarvis-shell", "usr/bin/jarvis-notes", "usr/lib/Jarvis/plugins/notes/jarvis-plugin.toml", "usr/lib/Jarvis/plugins/notes/skills/a/SKILL.md"];
  assert.deepEqual(missingFrom(entries, plugins, "appimage"), []);
  assert.deepEqual(missingFrom(entries.slice(0, 3), plugins, "appimage"), ["usr/lib/Jarvis/plugins/notes/skills/"]);
  // The program in the resources folder is not beside the executable.
  assert.deepEqual(missingFrom(["usr/lib/Jarvis/jarvis-notes", "usr/lib/Jarvis/plugins/notes/jarvis-plugin.toml"], NOTES, "appimage"), [
    "usr/bin/jarvis-notes",
  ]);
  assert.throws(() => missingFrom([], NOTES, "dmg"), /unknown installer format/);
});

test("a deb package is checked like the AppImage, its listing's ./ dropped", () => {
  const entries = ["./usr/bin/jarvis-shell", "./usr/bin/jarvis-notes", "./usr/lib/Jarvis/plugins/notes/jarvis-plugin.toml"];
  assert.deepEqual(missingFrom(entries, NOTES, "deb"), []);
  assert.deepEqual(missingFrom(entries.slice(0, 2), NOTES, "deb"), ["usr/lib/Jarvis/plugins/notes/jarvis-plugin.toml"]);
});

test("every shipped plugin brings its icon, staged, packaged and checked in the installer", async () => {
  for (const plugin of await shippedPlugins()) {
    assert.ok(plugin.icon, `${plugin.folder} names no icon`);
    assert.ok(existsSync(join(PLUGINS, plugin.folder, plugin.icon)), `${plugin.folder}/${plugin.icon}`);
  }
  const notes = [{ folder: "notes", programs: ["jarvis-notes"], skills: null, icon: "icon.svg" }];
  assert.deepEqual(stagingPlan(notes, WINDOWS).folders[1], {
    source: "notes/icon.svg",
    destination: "resources/plugins/notes/icon.svg",
  });
  assert.deepEqual(missingFrom(["jarvis-notes.exe", "plugins/notes/jarvis-plugin.toml"], notes, "nsis"), [
    "plugins/notes/icon.svg",
  ]);
  assert.throws(() => manifestIdentity('[plugin]\nicon = "../icon.svg"'), /\.svg file/);
});

test("a manifest placeholder is filled from the environment, and the plugin is left out without it", async () => {
  await temp(async (folder) => {
    const root = join(folder, "plugins");
    await mkdir(join(root, "outlook"), { recursive: true });
    await writeFile(
      join(root, "outlook", "jarvis-plugin.toml"),
      '[plugin]\nid = "jarvis.outlook"\n[[accounts]]\nclientId = "${JARVIS_TEST_CLIENT_ID}"\n[engine]\nmcp = [{ name = "o", bin = "jarvis-outlook" }]\n',
    );
    const filled = await shippedPlugins(root, ["outlook"], { JARVIS_TEST_CLIENT_ID: "app-id" });
    assert.equal(filled.length, 1);
    assert.match(filled[0].manifestText, /clientId = "app-id"/);
    assert.deepEqual(await shippedPlugins(root, ["outlook"], {}), []);
  });
});
