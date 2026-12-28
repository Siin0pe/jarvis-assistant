// The page's side of a function window's contract (ADR-0093, ADR-0110) has
// one source under the HUD, copied into each plugin's declared window folder:
// the copies are ignored by git and written at packaging and before `dev`,
// `check` and `test`. Run alone to refresh them:
//   node .github/scripts/plugins-bundle/window-script.mjs

import { copyFile, mkdir, readdir, readFile } from "node:fs/promises";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { manifestNeeds } from "./plan.mjs";

const REPO = resolve(dirname(fileURLToPath(import.meta.url)), "..", "..", "..");

/** The repository's `plugins/` folder. */
const PLUGINS = join(REPO, "plugins");

/** The one source of `jarvis-window.js`, beside the HUD's side of the contract. */
export const WINDOW_SCRIPT = join(REPO, "crates/jarvis-shell/src/lib/function-window/page/jarvis-window.js");

/**
 * Copies `jarvis-window.js` into the window folder of each plugin of `root`
 * whose manifest declares `[front.window]`. `source` is the one source.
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
    const target = join(folder, window, "jarvis-window.js");
    await mkdir(dirname(target), { recursive: true });
    await copyFile(source, target);
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  copyWindowScripts().catch((error) => {
    console.error(error.message);
    process.exitCode = 1;
  });
}
