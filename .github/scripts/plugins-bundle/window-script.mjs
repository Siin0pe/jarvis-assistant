// What every plugin window needs beside its own files: the page's side of the
// function window's contract (ADR-0093, ADR-0110) and of its words, each with
// one source under the HUD; Fluent, from npm, which reads them (ADR-0175);
// and `texts.js`, the plugin's catalogues as the module the shell serves.
// The copies are ignored by git and written at packaging and before `dev`,
// `check` and `test`. Run alone to refresh them:
//   node .github/scripts/plugins-bundle/window-script.mjs

import { copyFile, mkdir, readdir, readFile, writeFile } from "node:fs/promises";
import { existsSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { manifestNeeds } from "./plan.mjs";

const REPO = resolve(dirname(fileURLToPath(import.meta.url)), "..", "..", "..");

/** The repository's `plugins/` folder. */
const PLUGINS = join(REPO, "plugins");

const PAGE = join(REPO, "crates/jarvis-shell/src/lib/function-window/page");

/** The one source of `jarvis-window.js`, beside the HUD's side of the contract. */
export const WINDOW_SCRIPT = join(PAGE, "jarvis-window.js");

/** The one source of `jarvis-texts.js`, what reads a window's words. */
const TEXTS_SCRIPT = join(PAGE, "jarvis-texts.js");

/** The ES modules of `@fluent/bundle`: a page imports no package by name. */
function fluentFolder() {
  return join(dirname(createRequire(import.meta.url).resolve("@fluent/bundle")), "esm");
}

/** Writes `jarvis-texts.js` and Fluent into the window's folder `page`. */
async function writeWords(page) {
  const script = await readFile(TEXTS_SCRIPT, "utf8");
  await writeFile(join(page, "jarvis-texts.js"), script.replace('from "@fluent/bundle"', 'from "./fluent/index.js"'));
  const fluent = join(page, "fluent");
  await mkdir(fluent, { recursive: true });
  for (const name of await readdir(fluentFolder())) {
    if (name.endsWith(".js") || name.endsWith(".d.ts")) await copyFile(join(fluentFolder(), name), join(fluent, name));
  }
}

/**
 * Writes `texts.js` of the window's folder `page` from the catalogues of the
 * plugin in `folder`, as the shell writes the one it serves.
 */
async function writeTexts(folder, page) {
  const catalogues = {};
  for (const name of (await readdir(join(folder, "texts"))).sort()) {
    if (name.endsWith(".ftl")) catalogues[name.slice(0, -".ftl".length)] = await readFile(join(folder, "texts", name), "utf8");
  }
  await writeFile(join(page, "texts.js"), `export default ${JSON.stringify(catalogues)};\n`);
}

/**
 * Copies the page's scripts into the window folder of each plugin of `root`
 * whose manifest declares `[front.window]`, and writes the words of one that
 * has a `texts` folder. `source` is the one source of `jarvis-window.js`.
 */
export async function copyWindowScripts(root = PLUGINS, source = WINDOW_SCRIPT) {
  for (const entry of await readdir(root, { withFileTypes: true })) {
    if (!entry.isDirectory()) continue;
    const folder = join(root, entry.name);
    let manifest;
    try {
      manifest = await readFile(join(folder, "jarvis-plugin.toml"), "utf8");
    } catch (error) {
      if (error.code === "ENOENT") continue;
      throw error;
    }
    const window = manifestNeeds(manifest).window;
    if (window === null) continue;
    const page = join(folder, window);
    await mkdir(page, { recursive: true });
    await copyFile(source, join(page, "jarvis-window.js"));
    if (!existsSync(join(folder, "texts"))) continue;
    await writeWords(page);
    await writeTexts(folder, page);
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  copyWindowScripts().catch((error) => {
    console.error(error.message);
    process.exitCode = 1;
  });
}
