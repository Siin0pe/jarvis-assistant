// Whether a script is the one Node was started with, rather than imported by
// another script or a test.
import { realpathSync } from "node:fs";
import { fileURLToPath } from "node:url";

/**
 * Whether the module at `url` (its `import.meta.url`) is the script run.
 *
 * Node resolves the links of a module's address but leaves those of
 * `process.argv[1]`: compared as they are, a check started through a linked
 * folder would do nothing and succeed. `import.meta.main` says the same, once
 * Node calls it stable.
 */
export function isEntry(url) {
  const started = process.argv[1];
  return started !== undefined && realpathSync(started) === fileURLToPath(url);
}
