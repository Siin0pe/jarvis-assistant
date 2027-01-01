// The rules of the plugins' staging and of the installer check, as pure
// functions: what a manifest names, where each file goes in the bundle, and
// which shipped file a built installer lacks. They import nothing and touch
// no disk, so a test judges them alone.

/**
 * Replaces each `${NAME}` placeholder of `text` with `env[NAME]`, escaped for
 * a TOML basic string, and names those that have no non-empty value. A plugin
 * whose manifest keeps one unresolved is left out of the bundle.
 *
 * @param {string} text The manifest.
 * @param {Record<string, string | undefined>} [env] The variables, `process.env` by default.
 * @returns {{ text: string, missing: string[] }}
 */
export function expandManifest(text, env = process.env) {
  const missing = new Set();
  const expanded = text.replace(/\$\{([A-Z][A-Z0-9_]*)\}/g, (_, name) => {
    const value = env[name];
    if (typeof value !== "string" || value === "") {
      missing.add(name);
      return "";
    }
    return value.replaceAll("\\", "\\\\").replaceAll('"', '\\"').replace(/[\r\n]/g, "");
  });
  return { text: expanded, missing: [...missing] };
}

/**
 * What the bundle needs from a plugin's `jarvis-plugin.toml`: the programs of
 * its MCP servers (`bin = "…"`), its skills folder (`skills = "…"`) and the
 * folder of its window's page (`page = "<folder>/<file>"`), if any. Not a TOML parser: the manifests write each key on one line with a
 * basic string, and a value it cannot read fails rather than being skipped.
 *
 * @param {string} text The manifest.
 * @returns {{ programs: string[], skills: string | null, window: string | null }}
 */
export function manifestNeeds(text) {
  const lines = text.split(/\r?\n/).filter((line) => !line.trimStart().startsWith("#"));
  const values = (key) =>
    lines.flatMap((line) =>
      [...line.matchAll(new RegExp(`(?:^|[\\s{,])${key}\\s*=\\s*([^,}\\s]+)`, "g"))].map((match) => match[1]),
    );
  const strings = (key) =>
    values(key).map((value) => {
      const string = /^"([A-Za-z0-9_./-]+)"$/.exec(value);
      if (!string) {
        throw new Error(`the manifest's ${key} = ${value} is not a plain string`);
      }
      return string[1];
    });
  const programs = strings("bin");
  for (const program of programs) {
    if (program.includes("/") || program.includes(".")) {
      throw new Error(`the program ${program} must be a bare name (ADR-0237)`);
    }
  }
  // `./skills/` names the folder `skills`: the files are matched by prefix.
  const folder = (path) => path.replace(/^(\.\/)+/, "").replace(/\/+$/, "");
  const skills = strings("skills").map(folder);
  if (skills.length > 1) {
    throw new Error("the manifest names more than one skills folder");
  }
  const pages = strings("page");
  if (pages.length > 1) {
    throw new Error("the manifest names more than one window page");
  }
  const window = pages.length === 0 ? null : folder(pages[0].slice(0, Math.max(0, pages[0].lastIndexOf("/"))));
  if (window === "" || window?.split("/").includes("..")) {
    throw new Error(`the window page ${pages[0]} must sit in a folder of the plugin`);
  }
  return { programs, skills: skills[0] ?? null, window };
}

/**
 * The keys of a manifest's `[plugin]` section, each with its raw value. A line
 * of the section that is not a key on one line fails rather than being
 * skipped.
 *
 * @param {string} text The manifest.
 * @returns {Map<string, string>}
 */
export function pluginSection(text) {
  const values = new Map();
  let section = null;
  for (const raw of text.split(/\r?\n/)) {
    const line = raw.trim();
    const header = /^\[\[?([^\]]+)\]\]?\s*(?:#.*)?$/.exec(line);
    if (header) {
      section = header[1].trim();
    } else if (section === "plugin" && line !== "" && !line.startsWith("#")) {
      const key = /^([A-Za-z0-9_-]+)\s*=\s*(.*)$/.exec(line);
      if (!key) throw new Error(`the [plugin] line ${line} is not a key on one line`);
      values.set(key[1], key[2]);
    }
  }
  return values;
}

/**
 * The `[plugin]` section's `id`, `requires` (the plugins it needs, by
 * id, ADR-0237) and `icon` (an SVG file of the folder), as the manifests
 * write them: each key on one line, `id` and `icon` a basic string,
 * `requires` an array of them. `id` and `icon` are null when the section
 * names none; a value it cannot read fails rather than being skipped.
 *
 * @param {string} text The manifest.
 * @returns {{ id: string | null, requires: string[], icon: string | null }}
 */
export function manifestIdentity(text) {
  let id = null;
  let requires = [];
  let icon = null;
  for (const [key, raw] of pluginSection(text)) {
    if (key !== "id" && key !== "requires" && key !== "icon") continue;
    const value = raw.replace(/\s+#.*$/, "");
    if (key === "id") {
      const string = /^"([a-z0-9_.-]+)"$/.exec(value);
      if (!string) throw new Error(`the manifest's id = ${value} is not a plain string`);
      id = string[1];
    } else if (key === "icon") {
      const string = /^"([A-Za-z0-9_-][A-Za-z0-9_.-]*\.svg)"$/.exec(value);
      if (!string) throw new Error(`the manifest's icon = ${value} is not the name of an .svg file`);
      icon = string[1];
    } else {
      const array = /^\[(.*)\]$/.exec(value);
      const items = array ? array[1].split(",").map((item) => item.trim()).filter((item) => item !== "") : null;
      const ids = items?.map((item) => /^"([a-z0-9_.-]+)"$/.exec(item)?.[1]);
      if (!ids || ids.some((one) => one === undefined)) {
        throw new Error(`the manifest's requires = ${value} is not an array of plain strings on one line`);
      }
      requires = ids;
    }
  }
  return { id, requires, icon };
}

/**
 * What the shipped `plugins` need and an installer would lack: one line per
 * plugin a shipped plugin requires that no shipped plugin is.
 *
 * @param {Array<{ folder: string, id: string | null, requires: string[] }>} plugins
 * @returns {string[]}
 */
export function unshippedRequirements(plugins) {
  const shipped = new Set(plugins.map((plugin) => plugin.id));
  return plugins.flatMap((plugin) =>
    plugin.requires
      .filter((required) => !shipped.has(required))
      .map((required) => `plugins/${plugin.folder} needs ${required}, which is not shipped`),
  );
}

/** The suffix of a program on `triple`'s system. */
export function exeSuffix(triple) {
  return triple.includes("windows") ? ".exe" : "";
}

/**
 * The staging plan of the shipped plugins: the files to copy, relative to the
 * repository's `plugins/` (sources) and to `src-tauri` (destinations), and the
 * `bundle` part of the configuration naming them. A program is a sidecar
 * (`binaries/<name>-<triple>`, which Tauri writes beside the executable as
 * `<name>`); a manifest, its icon, its skills, window and catalogues folders are resources under `plugins/<folder>/`,
 * the folder the application reads (ADR-0237).
 *
 * @param {Array<{ folder: string, programs: string[], skills: string | null, window?: string | null, texts?: string | null, icon?: string | null }>} plugins
 * @param {string} triple The Rust target the installer is built for.
 * @returns {{ programs: Array<{ program: string, destination: string }>,
 *   folders: Array<{ source: string, destination: string }>,
 *   externalBin: string[], resources: Record<string, string> }}
 */
export function stagingPlan(plugins, triple) {
  const suffix = exeSuffix(triple);
  const programs = plugins.flatMap((plugin) =>
    plugin.programs.map((program) => ({ program, destination: `binaries/${program}-${triple}${suffix}` })),
  );
  const folders = plugins.flatMap((plugin) => [
    { source: `${plugin.folder}/jarvis-plugin.toml`, destination: `resources/plugins/${plugin.folder}/jarvis-plugin.toml` },
    ...[plugin.skills, plugin.window, plugin.texts]
      .filter((sub) => typeof sub === "string")
      .concat(plugin.icon ?? [])
      .map((sub) => ({ source: `${plugin.folder}/${sub}`, destination: `resources/plugins/${plugin.folder}/${sub}` })),
  ]);
  const resources = Object.fromEntries(
    folders.map(({ destination }) => [destination, destination.slice("resources/".length)]),
  );
  const externalBin = plugins.flatMap((plugin) => plugin.programs.map((program) => `binaries/${program}`));
  return { programs, folders, externalBin, resources };
}

/**
 * `config` (the release's `--config` object) with the plugins added. What
 * another step put there, the model server's sidecar and resources, is kept.
 */
export function withPlugins(config, bundle) {
  return {
    ...config,
    bundle: {
      ...config.bundle,
      externalBin: [...(config.bundle?.externalBin ?? []), ...bundle.externalBin],
      resources: { ...config.bundle?.resources, ...bundle.resources },
    },
  };
}

/**
 * Where the files of a shipped plugin land in an installer of `format`,
 * relative to the folder the executable is in (`programs`) and to the
 * resources folder (`resources`). Tauri writes a sidecar beside the
 * executable, and the resources beside it on Windows, under
 * `usr/lib/<productName>` in an AppImage and a deb package (`resource_dir`
 * of `tauri-utils`' `platform.rs`).
 */
const LAYOUTS = {
  nsis: { programs: "", resources: "" },
  appimage: { programs: "usr/bin/", resources: "usr/lib/Jarvis/" },
  // The development package the CI of a pull request builds on Linux.
  deb: { programs: "usr/bin/", resources: "usr/lib/Jarvis/" },
};

/**
 * The shipped files `entries` lacks: each plugin's manifest under
 * `plugins/<folder>/` of the resources, its skills and window folders when
 * it has them, and each program beside the executable. `entries` are the installer's
 * paths with `/` separators; an NSIS listing may put a prefix such as
 * `$INSTDIR/` before every one, which the check finds from the first
 * program, so that a file elsewhere in the archive does not count.
 *
 * @param {string[]} entries The files of the built installer.
 * @param {Array<{ folder: string, programs: string[], skills: string | null, window?: string | null }>} plugins
 * @param {"nsis" | "appimage" | "deb"} format
 * @returns {string[]} The missing files, as the installer would hold them.
 */
export function missingFrom(entries, plugins, format) {
  const layout = LAYOUTS[format];
  if (!layout) {
    throw new Error(`unknown installer format ${format}`);
  }
  const suffix = format === "nsis" ? ".exe" : "";
  const normalized = entries.map((entry) => entry.replaceAll("\\", "/").replace(/^\.?\/+/, ""));
  const prefix = installPrefix(normalized, plugins, layout, suffix);
  const has = (path) => normalized.includes(`${prefix}${path}`);
  const hasFolder = (path) => normalized.some((entry) => entry.startsWith(`${prefix}${path}/`));
  const missing = [];
  for (const plugin of plugins) {
    for (const program of plugin.programs) {
      const path = `${layout.programs}${program}${suffix}`;
      if (!has(path)) missing.push(path);
    }
    const manifest = `${layout.resources}plugins/${plugin.folder}/jarvis-plugin.toml`;
    if (!has(manifest)) missing.push(manifest);
    const icon = plugin.icon && `${layout.resources}plugins/${plugin.folder}/${plugin.icon}`;
    if (icon && !has(icon)) missing.push(icon);
    for (const sub of [plugin.skills, plugin.window, plugin.texts]) {
      if (typeof sub !== "string") continue;
      const folder = `${layout.resources}plugins/${plugin.folder}/${sub}`;
      if (!hasFolder(folder)) missing.push(`${folder}/`);
    }
  }
  return missing;
}

/** The prefix an NSIS listing puts before the installation's files, else "". */
function installPrefix(entries, plugins, layout, suffix) {
  const first = plugins.flatMap((plugin) => plugin.programs)[0];
  if (first === undefined) return "";
  const name = `${layout.programs}${first}${suffix}`;
  const found = entries.find((entry) => entry === name || entry.endsWith(`/${name}`));
  return found ? found.slice(0, found.length - name.length) : "";
}
