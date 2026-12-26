import assert from "node:assert/strict";
import test from "node:test";

import { cratesWithFeatures, passes } from "./check-features.mjs";

test("takes the crates that declare a feature, a default one included", () => {
  const packages = [
    { name: "plain", features: {} },
    { name: "mocked", features: { mock: [] } },
    { name: "downloads", features: { default: ["download"], download: [] } },
  ];
  assert.deepEqual(cratesWithFeatures(packages), ["mocked", "downloads"]);
});

test("checks each feature of the crates, without then with every target", () => {
  const libraries = ["hack", "check", "-p", "a", "-p", "b", "--each-feature", "--locked"];
  assert.deepEqual(passes(["a", "b"]), [libraries, [...libraries, "--all-targets"]]);
});
