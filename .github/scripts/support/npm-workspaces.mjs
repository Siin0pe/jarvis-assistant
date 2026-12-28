// Reads the root `package.json` and every declared workspace `package.json`.
// Shared leaf for the CI scripts that inspect npm workspaces: fails closed on
// non-array `workspaces` or glob/escaping entries.

import { readFileSync } from "node:fs";
import { join, posix } from "node:path";

/**
 * Reads the root `package.json` and every declared workspace `package.json`
 * under `repoRoot`, returning `{ dir, manifest }[]` (`dir === ""` for root).
 */
export function readNpmManifests(repoRoot = ".") {
  const rootManifest = JSON.parse(readFileSync(join(repoRoot, "package.json"), "utf8"));
  const manifests = [{ dir: "", manifest: rootManifest }];
  if (rootManifest.workspaces !== undefined) {
    if (!Array.isArray(rootManifest.workspaces)) {
      throw new Error("unsupported workspaces field in package.json: expected an array");
    }
    for (const raw of rootManifest.workspaces) {
      if (typeof raw !== "string" || /[*?[\]]/.test(raw)) {
        throw new Error(`unsupported workspace entry in package.json: ${JSON.stringify(raw)}`);
      }
      const dir = posix.normalize(raw.replaceAll("\\", "/")).replace(/^\/+|\/+$/g, "");
      if (dir.length === 0 || dir === "." || dir === ".." || dir.startsWith("../")) {
        throw new Error(`unsupported workspace entry in package.json: ${JSON.stringify(raw)}`);
      }
      const manifest = JSON.parse(readFileSync(join(repoRoot, dir, "package.json"), "utf8"));
      manifests.push({ dir, manifest });
    }
  }
  return manifests;
}
