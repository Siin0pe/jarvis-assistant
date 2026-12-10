// The rules of the llama-server fetch and staging, as pure functions: which
// archives the folder still needs, and where each file goes in the bundle.
// They import nothing and touch no disk, so a test judges them alone
// (JAR-288, the `squares` model: data in, data out).

/**
 * The name a file takes in the bundle: the OpenMP license is renamed so it
 * cannot collide with another license beside the executable.
 *
 * @param {string} name The file's name in the archive.
 * @param {object} release The release data.
 * @returns {string} Its name in the bundle.
 */
export function bundledName(name, release) {
  return name === release.licenseEntry ? release.licenseName : name;
}

/**
 * The archives of `release` whose files are not all in `present`.
 *
 * @param {Array<{ entries: string[] }>} archives The release's archives.
 * @param {Set<string>} present The names of the files already extracted.
 * @returns {Array<object>} The archives to download, in the release's order.
 */
export function archivesToFetch(archives, present) {
  return archives.filter((archive) => !archive.entries.every((name) => present.has(name)));
}

/**
 * The staging plan of `names`: the file to copy where, and the `bundle` part
 * of the configuration that names the sidecar and the resources.
 *
 * @param {string[]} names The extracted files.
 * @param {object} release The release data.
 * @returns {{ copies: Array<{ source: string, destination: string }>,
 *   externalBin: string[], resources: Record<string, string> }}
 */
export function stagingPlan(names, release) {
  const copies = names
    .filter((name) => name !== "llama-server.exe")
    .map((name) => ({ source: name, destination: bundledName(name, release) }));
  const resources = Object.fromEntries(
    copies.map(({ destination }) => [`resources/llama-server/${destination}`, destination]),
  );
  resources[release.notice] = release.noticeName;
  return { copies, externalBin: ["binaries/llama-server"], resources };
}
