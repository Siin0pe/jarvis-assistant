// The plugins the installers ship (ADR-0240): their programs, built
// in release by the workflow, become Tauri sidecars, and their folders
// (manifest and skills) resources under `plugins/`, the folder the
// application reads (ADR-0237). Then the built installer is listed, and the
// release fails when a shipped plugin is missing from it: what is checked is
// what was produced, not the configuration.
//
// Usage:
//   node .github/scripts/plugins-bundle.mjs packages
//       the `cargo build` arguments that build the shipped programs
//   node .github/scripts/plugins-bundle.mjs stage <src-tauri-folder> <cargo-release-folder> <triple> <config-file>
//       copies them where Tauri reads them, and adds them to the release's
//       `--config` file (after the model server's step: what it added is kept)
//   node .github/scripts/plugins-bundle.mjs check <nsis|appimage|deb> <installer>
//       lists the installer and fails on a missing plugin file
//
// `tauri.conf.json` itself names no plugin: the CI builds of a pull request
// build no program for it (like the model server, ADR-0242).

import { execFileSync } from "node:child_process";
import { existsSync } from "node:fs";
import { cp, copyFile, mkdir, mkdtemp, readFile, readdir, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join, relative, resolve, sep } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import {
  exeSuffix,
  expandManifest,
  manifestIdentity,
  manifestNeeds,
  missingFrom,
  stagingPlan,
  unshippedRequirements,
  withPlugins,
} from "./plugins-bundle/plan.mjs";
import { HELD, SHIPPED } from "./plugins-bundle/shipped.mjs";
import { copyWindowScripts } from "./plugins-bundle/window-script.mjs";

export { HELD, SHIPPED };

/** The repository's `plugins/` folder. */
export const PLUGINS = resolve(dirname(fileURLToPath(import.meta.url)), "..", "..", "plugins");

/**
 * The shipped plugins, as their manifests name them. A folder with no
 * manifest fails: the installer would ship a plugin the application refuses.
 * So does a plugin that requires one not shipped: it could never be turned
 * on (ADR-0237). A shipped plugin whose manifest keeps a `${NAME}` placeholder
 * the build does not fill in is left out.
 */
export async function shippedPlugins(root = PLUGINS, shipped = SHIPPED, env = process.env) {
  const plugins = await Promise.all(
    shipped.map(async (folder) => {
      const source = await readFile(join(root, folder, "jarvis-plugin.toml"), "utf8");
      const { text, missing } = expandManifest(source, env);
      if (missing.length > 0) {
        return null;
      }
      const needs = manifestNeeds(text);
      if (needs.programs.length === 0) {
        throw new Error(`plugins/${folder} names no program to ship`);
      }
      const texts = existsSync(join(root, folder, "texts")) ? "texts" : null;
      return { folder, ...needs, texts, ...manifestIdentity(text), manifestText: text };
    }),
  );
  const kept = plugins.filter((plugin) => plugin !== null);
  const unshipped = unshippedRequirements(kept);
  if (unshipped.length > 0) {
    throw new Error(unshipped.join("\n"));
  }
  return kept;
}

/** The `cargo build` arguments of the shipped programs: one package each. */
export function packageArguments(plugins) {
  return plugins.flatMap((plugin) => plugin.programs.flatMap((program) => ["-p", program]));
}

/**
 * Copies the programs from `release` (Cargo's `target/release`) and the
 * plugins' folders from `root` into `tauriFolder`. Returns the `bundle` part
 * of the configuration that names them.
 */
export async function stage(plugins, { root = PLUGINS, release, tauriFolder, triple }) {
  await copyWindowScripts(root);
  const plan = stagingPlan(plugins, triple);
  await mkdir(join(tauriFolder, "binaries"), { recursive: true });
  for (const { program, destination } of plan.programs) {
    const built = join(release, `${program}${exeSuffix(triple)}`);
    if (!existsSync(built)) {
      throw new Error(`${built} is missing: build it first (cargo build --release -p ${program})`);
    }
    await copyFile(built, join(tauriFolder, destination));
  }
  const manifests = new Map(plugins.map((plugin) => [`${plugin.folder}/jarvis-plugin.toml`, plugin.manifestText]));
  for (const { source, destination } of plan.folders) {
    const target = join(tauriFolder, destination);
    await mkdir(dirname(target), { recursive: true });
    const manifest = manifests.get(source);
    if (manifest !== undefined) {
      await writeFile(target, manifest);
    } else {
      await cp(join(root, source), target, { recursive: true });
    }
  }
  return { externalBin: plan.externalBin, resources: plan.resources };
}

/** Every file under `folder`, relative, with `/` separators. */
export async function filesUnder(folder) {
  const entries = await readdir(folder, { recursive: true, withFileTypes: true });
  return entries
    .filter((entry) => entry.isFile() || entry.isSymbolicLink())
    .map((entry) => relative(folder, join(entry.parentPath, entry.name)).split(sep).join("/"));
}

/** The files 7-Zip lists in `archive` (a `.zip`, an NSIS installer), folders left out. */
export function sevenZipEntries(archive) {
  return execFileSync("7z", ["l", "-ba", "-slt", archive], { encoding: "utf8", maxBuffer: 64 * 1024 * 1024 })
    .split(/\r?\n\r?\n/)
    .filter((block) => !/^Folder = \+/m.test(block))
    .flatMap((block) => /^Path = (.+?)\r?$/m.exec(block)?.[1] ?? []);
}

/** The files of a built installer. */
async function installerEntries(format, installer) {
  if (format === "nsis") {
    // 7-Zip reads NSIS installers; it is on GitHub's Windows runners.
    return sevenZipEntries(installer);
  }
  if (format === "deb") {
    // `dpkg-deb -c` lists the data archive like `tar -tv`: the path is last.
    const listing = execFileSync("dpkg-deb", ["-c", installer], { encoding: "utf8", maxBuffer: 64 * 1024 * 1024 });
    return listing
      .split(/\r?\n/)
      .filter((line) => line.startsWith("-"))
      .map((line) => line.split(/\s+/).slice(5).join(" "));
  }
  if (format === "appimage") {
    // The AppImage runtime extracts its own squashfs, with no FUSE.
    const folder = await mkdtemp(join(tmpdir(), "appimage-"));
    try {
      execFileSync(resolve(installer), ["--appimage-extract"], { cwd: folder, stdio: "ignore" });
      return await filesUnder(join(folder, "squashfs-root"));
    } finally {
      await rm(folder, { recursive: true, force: true });
    }
  }
  throw new Error(`unknown installer format ${format}`);
}

async function main() {
  const [command, ...rest] = process.argv.slice(2);
  const plugins = await shippedPlugins();
  if (command === "packages") {
    console.log(packageArguments(plugins).join(" "));
    return;
  }
  if (command === "stage" && rest.length === 4) {
    const [tauriFolder, release, triple, configFile] = rest;
    const bundle = await stage(plugins, { release: resolve(release), tauriFolder: resolve(tauriFolder), triple });
    const config = JSON.parse(await readFile(configFile, "utf8"));
    await writeFile(configFile, JSON.stringify(withPlugins(config, bundle)));
    console.log(`plugins staged for ${triple}: ${plugins.map((plugin) => plugin.folder).join(", ")}`);
    return;
  }
  if (command === "check" && rest.length === 2) {
    const [format, installer] = rest;
    const entries = await installerEntries(format, installer);
    const missing = missingFrom(entries, plugins, format);
    if (missing.length > 0) {
      throw new Error(
        `${installer} lacks shipped plugin files:\n  ${missing.join("\n  ")}\n` +
          `It holds ${entries.length} files.`,
      );
    }
    console.log(`${installer}: every shipped plugin is there (${plugins.map((plugin) => plugin.folder).join(", ")})`);
    return;
  }
  throw new Error(
    "usage: plugins-bundle.mjs packages | stage <src-tauri> <cargo-release> <triple> <config-file> | check <nsis|appimage|deb> <installer>",
  );
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  main().catch((error) => {
    console.error(error.message);
    process.exitCode = 1;
  });
}
