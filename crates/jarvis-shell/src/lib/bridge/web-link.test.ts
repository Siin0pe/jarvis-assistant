import { describe, expect, it } from "vitest";
import cases from "./link-cases.json";
import { linkOf } from "./web-link";

// Every way to write this machine's own addresses.
describe("linkOf", () => {
  it("never links this machine's own addresses, nor anything but http and https", () => {
    for (const url of cases.refused) expect(linkOf(url), url).toBeNull();
  });

  it("keeps the other web addresses, normalized", () => {
    for (const [url, href] of cases.allowed) expect(linkOf(url)).toBe(href);
  });
});
