// The newer of two readings of the settings, by revision (JAR-150, JAR-152,
// JAR-247): an answer to `settings.get` and a `settings.changed` may come in
// either order. On equal revisions the second reading wins, as the two
// readings then describe the same state.

import type { CoreSettings } from "../protocol/CoreSettings";

/** The newer of two readings of the settings, by revision; either may be missing. */
export function newest(a: CoreSettings | null, b: CoreSettings | null): CoreSettings | null {
  if (a === null) return b;
  if (b === null) return a;
  return b.revision >= a.revision ? b : a;
}
