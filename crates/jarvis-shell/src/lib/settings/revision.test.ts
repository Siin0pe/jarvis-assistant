// The newer of two readings of the settings (JAR-150, JAR-152, JAR-247):
// an answer to `settings.get` and a `settings.changed` may come in either
// order.
import { describe, expect, it } from "vitest";
import type { CoreSettings } from "../protocol/CoreSettings";
import { newest } from "./revision";

const at = (revision: number) => ({ revision }) as CoreSettings;

describe("newest", () => {
  it("keeps the higher revision, whichever came first", () => {
    expect(newest(at(4), at(5))?.revision).toBe(5);
    expect(newest(at(6), at(5))?.revision).toBe(6);
    expect(newest(null, at(2))?.revision).toBe(2);
    expect(newest(at(3), null)?.revision).toBe(3);
    expect(newest(null, null)).toBeNull();
  });

  it("takes the later reading when both have the same revision", () => {
    const first = at(7);
    const second = at(7);
    expect(newest(first, second)).toBe(second);
  });
});
