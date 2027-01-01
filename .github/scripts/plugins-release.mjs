// The plugins' packages and their signed list (ADR-0249): one `.zip` per
// plugin and per system, and `plugins.json`, which `tauri signer sign` signs.
// `plugins-release.yml` publishes them; the CI of a pull request builds and
// checks them with a throwaway key (`.github/actions/plugin-packages`).
//
// Usage:
//   node .github/scripts/plugins-release.mjs latest <asset>...
//       prints the published list to follow, if any
//   node .github/scripts/plugins-release.mjs packages
//       the `cargo build` arguments of every packaged program
//   node .github/scripts/plugins-release.mjs pack <cargo-release> <triple> <packages-folder>
//   node .github/scripts/plugins-release.mjs list <packages-folder> <out-folder> --repo <owner/repo>
//       [--commit <sha>]
//       [--previous <list> --pubkey <key>] [--system <system>]
//       writes the next list and copies the packages it adds beside it
//   node .github/scripts/plugins-release.mjs verify <folder> --pubkey <key>
//       [--previous <list>] [--system <system>]
//       checks the signature, every package and its files
//
// A list and its signature are `<name>.json` and `<name>.json.sig`.

import { execFileSync } from "node:child_process";
import { copyFile, mkdir, mkdtemp, readFile, readdir, rm, stat, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { parseArgs } from "node:util";

import { sha256File } from "./download.mjs";
import { PLUGINS, filesUnder, packageArguments, sevenZipEntries, shippedPlugins } from "./plugins-bundle.mjs";
import {
  SYSTEMS,
  buildList,
  contentDigest,
  contentProblems,
  latestSignedList,
  listProblems,
  manifestEntry,
  packageFiles,
  packageName,
  systemOf,
} from "./plugins-bundle/catalogue.mjs";
import { verifySignature } from "./plugins-bundle/minisign.mjs";
import { exeSuffix } from "./plugins-bundle/plan.mjs";
import { OFFERED, SHIPPED, WITHDRAWN } from "./plugins-bundle/shipped.mjs";
import { copyWindowScripts } from "./plugins-bundle/window-script.mjs";

/** Every packaged plugin, with what its folder says. */
export async function listedPlugins() {
  await copyWindowScripts();
  const plugins = await shippedPlugins(PLUGINS, [...SHIPPED, ...OFFERED]);
  return Promise.all(
    plugins.map(async (plugin) => {
      const folder = join(PLUGINS, plugin.folder);
      const sources = await filesUnder(folder);
      const files = await Promise.all(
        sources.map(async (path) => ({
          path,
          bytes:
            path === "jarvis-plugin.toml"
              ? Buffer.from(plugin.manifestText)
              : await readFile(join(folder, path)),
        })),
      );
      const manifest = manifestEntry(plugin.manifestText);
      return { ...plugin, manifest, sources, digest: contentDigest(files) };
    }),
  );
}

async function pack(release, triple, out) {
  const system = systemOf(triple);
  await mkdir(out, { recursive: true });
  for (const plugin of await listedPlugins()) {
    const staging = await mkdtemp(join(tmpdir(), "plugin-"));
    try {
      const programs = plugin.programs.map((program) => `${program}${exeSuffix(triple)}`);
      for (const path of packageFiles(plugin, system, plugin.sources)) {
        const source = join(programs.includes(path) ? release : join(PLUGINS, plugin.folder), path);
        await mkdir(dirname(join(staging, path)), { recursive: true });
        if (path === "jarvis-plugin.toml") {
          await writeFile(join(staging, path), plugin.manifestText);
        } else {
          await copyFile(source, join(staging, path));
        }
      }
      const archive = join(out, packageName(plugin.folder, plugin.manifest.version, system));
      // `a` adds to an existing archive: an earlier one must not survive.
      await rm(archive, { force: true });
      execFileSync("7z", ["a", "-tzip", archive, ...(await readdir(staging))], { cwd: staging, stdio: "ignore" });
      console.log(archive);
    } finally {
      await rm(staging, { recursive: true, force: true });
    }
  }
}

function archiveEntries(archive) {
  return sevenZipEntries(archive).map((path) => path.replaceAll("\\", "/"));
}

/** Size and SHA-256 of every `.zip` of `folder`. */
export async function packagesIn(folder) {
  const names = (await readdir(folder)).filter((name) => name.endsWith(".zip"));
  return new Map(
    await Promise.all(
      names.map(async (name) => {
        const path = join(folder, name);
        return [name, { size: (await stat(path)).size, sha256: await sha256File(path) }];
      }),
    ),
  );
}

/** A list whose signature the key checks; anything else throws. */
export async function signedList(path, publicKey) {
  if (!publicKey) throw new Error("a list is read with the public key that signs it (--pubkey)");
  const bytes = await readFile(path);
  verifySignature(bytes, await readFile(`${path}.sig`, "utf8"), publicKey);
  return JSON.parse(bytes.toString("utf8"));
}

/** Everything wrong with the signed list of `folder`; throws on a bad signature. */
export async function verifyFolder(folder, { plugins, publicKey, previous = null, systems = SYSTEMS, entries = archiveEntries }) {
  const list = await signedList(join(folder, "plugins.json"), publicKey);
  const packages = await packagesIn(folder);
  const problems = listProblems({ list, plugins, packages, previous, systems });
  for (const plugin of plugins) {
    for (const system of systems) {
      const name = packageName(plugin.folder, plugin.manifest.version, system);
      if (packages.has(name)) {
        const expected = packageFiles(plugin, system, plugin.sources);
        problems.push(...contentProblems(name, expected, entries(join(folder, name))));
      }
    }
  }
  return problems;
}

async function main() {
  const { positionals, values } = parseArgs({
    allowPositionals: true,
    options: {
      repo: { type: "string" },
      commit: { type: "string" },
      previous: { type: "string" },
      pubkey: { type: "string" },
      system: { type: "string", multiple: true },
    },
  });
  const [command, ...rest] = positionals;
  const systems = values.system ?? SYSTEMS;
  const previous = values.previous ? await signedList(values.previous, values.pubkey) : null;
  if (command === "latest") {
    console.log(latestSignedList(rest) ?? "");
  } else if (command === "packages" && rest.length === 0) {
    console.log(packageArguments(await listedPlugins()).join(" "));
  } else if (command === "pack" && rest.length === 3) {
    const [release, triple, out] = rest;
    await pack(resolve(release), triple, resolve(out));
  } else if (command === "list" && rest.length === 2) {
    const [from, out] = rest;
    const { list, added } = buildList({
      plugins: await listedPlugins(),
      packages: await packagesIn(from),
      previous,
      withdrawn: WITHDRAWN,
      systems,
      repo: values.repo,
      commit: values.commit,
    });
    await mkdir(out, { recursive: true });
    await Promise.all(added.map((name) => copyFile(join(from, name), join(out, name))));
    await writeFile(join(out, "plugins.json"), `${JSON.stringify(list, null, 2)}\n`);
    console.log(`list ${list.number}: ${list.plugins.length} plugins, ${added.length} new packages`);
  } else if (command === "verify" && rest.length === 1) {
    const plugins = await listedPlugins();
    const problems = await verifyFolder(resolve(rest[0]), { plugins, publicKey: values.pubkey, previous, systems });
    if (problems.length > 0) throw new Error(problems.join("\n"));
    console.log("the list is signed and every package is the one it names");
  } else {
    throw new Error("usage: plugins-release.mjs latest | packages | pack | list | verify (see the file's head)");
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  main().catch((error) => {
    console.error(error.message);
    process.exitCode = 1;
  });
}
