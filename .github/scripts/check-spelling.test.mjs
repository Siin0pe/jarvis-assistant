import assert from "node:assert/strict";
import test from "node:test";

import { prose } from "./check-spelling.mjs";

const words = (path, text) => prose(path, text)?.map((line) => line.trim().replace(/\s+/g, " "));

test("Markdown is read without its code", () => {
  const text = "The color `color` of [a](color.md) and a.color\n```\ncolor\n```\nafter";
  assert.deepEqual(words("docs/x.md", text), ["The color of [a and", "", "", "", "after"]);
});

test("code is read in its comments only, line for line", () => {
  // Joined, so that the check does not read a comment in this line.
  const text = "let color = 1; /" + "/ the color\n/// A color.\n/* color\n * color */\nlet x = \"https://color\";\n# [color]";
  assert.deepEqual(words("x.rs", text), ["// the color", "A color.", "color", "color */", "", "[color]"]);
  assert.deepEqual(words("x.rs", "#[serde(color)]"), [""]);
});

test("an English catalogue is read without its identifiers", () => {
  assert.deepEqual(words("x/en.ftl", "theme-color = The color { $color }"), ["The color"]);
  assert.equal(words("x/fr.ftl", "a = color"), undefined);
});

test("a proper name keeps its spelling", () => {
  assert.deepEqual(words("README.md", "Under the MIT License, in LICENSE; a license"), ["Under the , in ; a license"]);
});

test("vendored code and data files are not read", () => {
  assert.equal(prose("vendor/x/README.md", "color"), null);
  assert.equal(prose("x.json", "// color"), null);
});
