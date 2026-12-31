// The rules of the signed list of plugins (ADR-0138), as pure functions: what
// the list says of a plugin, which version may be published, and what a list
// and the packages beside it lack or hold in excess. No disk, no network.

import { createHash } from "node:crypto";

import { REPO_PATTERN } from "../release-updater-json.mjs";
import { exeSuffix, pluginSection } from "./plan.mjs";

/** The list's format, which the application reads before anything else. */
export const FORMAT = 1;

/** The systems a plugin is packaged for, the ones the release builds. */
export const SYSTEMS = ["windows-x86_64", "linux-x86_64"];

/** The fixed GitHub Release that holds the list and the packages. */
export const RELEASE = "plugins";

const STRING = /^("(?:[^"\\]|\\.)*")\s*(?:#.*)?$/;
const ENGLISH = /^\{\s*en\s*=\s*("(?:[^"\\]|\\.)*")\s*(?:,\s*[a-z]+\s*=\s*"(?:[^"\\]|\\.)*"\s*)*\}\s*(?:#.*)?$/;
const ARRAY = /^\[\s*((?:"[A-Za-z0-9_.:-]+"\s*(?:,\s*)?)*)\]\s*(?:#.*)?$/;

export function sha256(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}

/** The list's name of the system of a Rust target. */
export function systemOf(triple) {
  if (triple === "x86_64-pc-windows-msvc") return "windows-x86_64";
  if (triple === "x86_64-unknown-linux-gnu") return "linux-x86_64";
  throw new Error(`no plugin is packaged for ${triple}`);
}

export function packageName(folder, version, system) {
  return `${folder}-${version}-${system}.zip`;
}

/**
 * What the list says of a plugin, from the `[plugin]` section of its
 * manifest, each key on one line. A missing key, a line of the section or a
 * value it cannot read fails: the list would otherwise say less than the
 * plugin asks.
 */
export function manifestEntry(text) {
  const values = pluginSection(text);
  const string = (key) => {
    const found = STRING.exec(values.get(key) ?? "");
    if (!found) throw new Error(`the manifest's ${key} is not a string on one line`);
    return JSON.parse(found[1]);
  };
  // The list says the English text of a table per language: the installed
  // applications read it as a string.
  const english = (key) => {
    const found = ENGLISH.exec(values.get(key) ?? "");
    return found ? JSON.parse(found[1]) : string(key);
  };
  const array = (key) => {
    if (!values.has(key)) return [];
    const found = ARRAY.exec(values.get(key));
    if (!found) throw new Error(`the manifest's ${key} is not an array of strings on one line`);
    return [...found[1].matchAll(/"([^"]*)"/g)].map((item) => item[1]);
  };
  return {
    id: string("id"),
    name: english("name"),
    description: english("description"),
    version: string("version"),
    api: string("api"),
    ...(values.has("icon") ? { icon: string("icon") } : {}),
    permissions: array("permissions"),
    hosts: array("hosts"),
    requires: array("requires"),
  };
}

/**
 * A digest of a plugin's folder, without its tests and its README: what says
 * whether a version's content changed. The programs are not compared, two
 * builds of one source differ.
 *
 * @param {Array<{ path: string, bytes: Buffer }>} files
 */
export function contentDigest(files) {
  const kept = files
    .filter(({ path }) => !path.startsWith("tests/") && path !== "README.md")
    .map(({ path, bytes }) => `${path}\0${sha256(bytes)}\n`)
    .sort();
  return sha256(kept.join(""));
}

export function compareVersions(left, right) {
  const parts = (version) => {
    const found = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.exec(version);
    if (!found) throw new Error(`the version ${version} is not x.y.z`);
    return found.slice(1).map(Number);
  };
  const [a, b] = [parts(left), parts(right)];
  const index = a.findIndex((part, at) => part !== b[at]);
  return index < 0 ? 0 : Math.sign(a[index] - b[index]);
}

/**
 * The files a plugin's package holds, no more, no less: its manifest, its
 * programs, its icon, and every file of its skills, window and catalogues
 * folders. A declared folder with no file or a missing icon fails: the
 * package would be published without it.
 */
export function packageFiles(plugin, system, sources) {
  const suffix = exeSuffix(system.startsWith("windows") ? "windows" : "linux");
  const folders = [plugin.skills, plugin.window, plugin.texts].filter((folder) => typeof folder === "string");
  for (const folder of folders) {
    if (!sources.some((path) => path.startsWith(`${folder}/`))) {
      throw new Error(`plugins/${plugin.folder} declares ${folder}/, which holds no file`);
    }
  }
  if (plugin.icon && !sources.includes(plugin.icon)) {
    throw new Error(`plugins/${plugin.folder} declares ${plugin.icon}, which is not there`);
  }
  return [
    "jarvis-plugin.toml",
    ...(plugin.icon ? [plugin.icon] : []),
    ...plugin.programs.map((program) => `${program}${suffix}`),
    ...sources.filter((path) => folders.some((folder) => path.startsWith(`${folder}/`))),
  ];
}

export function contentProblems(name, expected, entries) {
  return [
    ...expected.filter((path) => !entries.includes(path)).map((path) => `${name} lacks ${path}`),
    ...entries.filter((path) => !expected.includes(path)).map((path) => `${name} holds ${path}, which is not the plugin's`),
  ];
}

/**
 * The last published list among a Release's assets that has its signature, or
 * null when nothing was published. A current list with no numbered one beside
 * it fails: the numbers would start again.
 */
export function latestSignedList(assets) {
  const numbered = assets.flatMap((name) => {
    const found = /^plugins-(\d+)\.json$/.exec(name);
    return found && assets.includes(`${name}.sig`) ? [{ name, number: Number(found[1]) }] : [];
  });
  if (numbered.length === 0 && assets.includes("plugins.json")) {
    throw new Error("the Release has a plugins.json and no signed plugins-<number>.json: put them back");
  }
  return numbered.sort((a, b) => b.number - a.number)[0]?.name ?? null;
}

/** Every plugin a list has published, those it no longer offers included. */
function everPublished(list) {
  return [...(list?.plugins ?? []), ...(list?.retired ?? [])];
}

/** A withdrawal that names no version ever published withdraws nothing. */
function checkWithdrawals(withdrawn, plugins, previous) {
  const known = [...plugins.map((plugin) => plugin.manifest), ...everPublished(previous)];
  for (const { id, version } of withdrawn) {
    if (!known.some((plugin) => plugin.id === id && compareVersions(version, plugin.version) <= 0)) {
      throw new Error(`WITHDRAWN names ${id} ${version}, which was never published`);
    }
  }
}

/**
 * A package is named after its folder, a version is kept by id: a folder and an
 * id stay together, or a package already published would be uploaded again
 * under its name. `retired` keeps the pair of a plugin no longer offered.
 */
function checkFolders(plugins, previous) {
  for (const old of everPublished(previous)) {
    const [{ system, url }] = old.packages;
    const folder = url.slice(url.lastIndexOf("/") + 1, -`-${old.version}-${system}.zip`.length);
    for (const plugin of plugins) {
      if ((plugin.folder === folder) !== (plugin.manifest.id === old.id)) {
        throw new Error(`${old.id} was published from plugins/${folder}: keep its folder and its id together`);
      }
    }
  }
}

/**
 * The next list. A version already published keeps its packages as they were
 * published, and fails if the plugin's content changed; a lower or withdrawn
 * version fails. A plugin no longer offered is kept as `retired`, so that this
 * still holds if it comes back. The number only goes up. `commit` is the one
 * the list is made from, which the next publication must descend from.
 *
 * @param {object} input
 * @param {Array<{ folder: string, manifest: object, digest: string }>} input.plugins
 * @param {Map<string, { size: number, sha256: string }>} input.packages The built packages, by name.
 * @param {object | null} input.previous The published list, its signature already checked.
 * @returns {{ list: object, added: string[] }} `added`: the packages to publish.
 */
export function buildList({ plugins, packages, previous, withdrawn, systems, repo, commit }) {
  if (!REPO_PATTERN.test(repo ?? "")) throw new Error(`expected an owner/repo slug, got ${JSON.stringify(repo)}`);
  checkWithdrawals(withdrawn, plugins, previous);
  checkFolders(plugins, previous);
  const gone = new Map(
    [...(previous?.withdrawn ?? []), ...withdrawn].map(({ id, version }) => [`${id}@${version}`, { id, version }]),
  );
  const added = [];
  const entries = plugins.map(({ folder, manifest, digest }) => {
    const { id, version } = manifest;
    if (gone.has(`${id}@${version}`)) throw new Error(`${id} ${version} is withdrawn: raise its version`);
    const published = everPublished(previous).find((plugin) => plugin.id === id);
    // A first version is compared too, so that an unreadable one fails now.
    const order = compareVersions(version, published?.version ?? "0.0.0");
    if (order < 0) throw new Error(`${id} ${version} is older than the published ${published.version}`);
    if (published && order === 0) {
      if (published.contentSha256 !== digest) {
        throw new Error(`plugins/${folder} changed but its version is still ${version}: raise it in its manifest`);
      }
      return published;
    }
    const built = systems.map((system) => {
      const name = packageName(folder, version, system);
      const found = packages.get(name);
      if (!found) throw new Error(`the package ${name} is missing`);
      added.push(name);
      const url = `https://github.com/${repo}/releases/download/${RELEASE}/${name}`;
      return { system, url, size: found.size, sha256: found.sha256 };
    });
    return { ...manifest, contentSha256: digest, packages: built };
  });
  const list = {
    format: FORMAT,
    number: (previous?.number ?? 0) + 1,
    ...(commit ? { commit } : {}),
    plugins: entries,
    retired: everPublished(previous).filter((old) => !entries.some((entry) => entry.id === old.id)),
    withdrawn: [...gone.values()],
  };
  return { list, added };
}

/**
 * What is wrong between a list and the packages beside it: a listed plugin or
 * system with no package, a package that is neither there nor already
 * published, one whose bytes are not the listed ones, and one not listed.
 *
 * @param {object} input
 * @param {Array<{ folder: string, manifest: object }>} input.plugins The plugins the list must hold.
 * @param {Map<string, { size: number, sha256: string }>} input.packages The packages beside the list.
 */
export function listProblems({ list, plugins, packages, previous, systems }) {
  if (list.format !== FORMAT) return [`the list's format is ${list.format}, not ${FORMAT}`];
  const problems = [];
  if (!Number.isSafeInteger(list.number) || list.number <= (previous?.number ?? 0)) {
    problems.push(`the list's number ${list.number} does not go up`);
  }
  const listed = new Set();
  for (const { folder, manifest } of plugins) {
    const entry = list.plugins.find((plugin) => plugin.id === manifest.id);
    if (!entry) {
      problems.push(`${manifest.id} is not in the list`);
      continue;
    }
    for (const system of systems) {
      const name = packageName(folder, entry.version, system);
      const wanted = entry.packages.find((one) => one.system === system);
      if (!wanted) {
        problems.push(`${manifest.id} has no package for ${system}`);
        continue;
      }
      listed.add(name);
      const found = packages.get(name);
      if (!found) {
        const published = everPublished(previous)
          .find((plugin) => plugin.id === entry.id && plugin.version === entry.version)
          ?.packages.find((one) => one.system === system);
        if (published?.sha256 !== wanted.sha256) problems.push(`the package ${name} is missing`);
      } else if (found.size !== wanted.size || found.sha256 !== wanted.sha256) {
        problems.push(`the package ${name} is not the one the list signs`);
      }
    }
  }
  for (const name of packages.keys()) {
    if (!listed.has(name)) problems.push(`the package ${name} is not in the list`);
  }
  return problems;
}
