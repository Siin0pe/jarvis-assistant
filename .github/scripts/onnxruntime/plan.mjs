// The rule of the ONNX Runtime fetch, as a pure function: which files the
// folder still needs. It imports nothing and touches no disk, so a test
// judges it alone (JAR-288, the `squares` model: data in, data out).

/**
 * The files missing from `digests`, an entry being kept only when its digest
 * is exactly the release's.
 *
 * @param {Array<{ name: string, sha256: string }>} files The release's files.
 * @param {Map<string, string>} digests The digest of each file already in the
 * folder, by name; a file that is absent has no entry.
 * @returns {Array<object>} The files to download, in the release's order.
 */
export function missingFiles(files, digests) {
  return files.filter((file) => digests.get(file.name) !== file.sha256);
}
