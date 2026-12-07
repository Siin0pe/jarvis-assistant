// Checks the text colors of both themes of tokens.css against WCAG 2.2's
// contrast minimum (1.4.3, 4.5:1 for normal text; ENF-07), on every surface.
// Run: node --test crates/jarvis-shell/src/lib/design/
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const css = readFileSync(new URL("./tokens.css", import.meta.url), "utf8");

/** The `--color-*: #hex` declarations of the first block whose selector matches. */
export function themeColors(source, selector) {
  const start = source.indexOf(`${selector} {`);
  assert.notEqual(start, -1, `no block for ${selector}`);
  const body = source.slice(start, source.indexOf("}", start));
  const colors = {};
  for (const [, name, hex] of body.matchAll(/--color-([a-z-]+):\s*(#[0-9a-f]{6})\s*;/gi)) {
    colors[name] = hex;
  }
  return colors;
}

/** WCAG 2.2 relative luminance of a `#rrggbb` color. */
export function luminance(hex) {
  const channels = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
  const [r, g, b] = channels.map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** WCAG 2.2 contrast ratio of two `#rrggbb` colors. */
export function contrast(a, b) {
  const [light, dark] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (light + 0.05) / (dark + 0.05);
}

/** The names of every `--color-*` declaration of the block, whatever its value. */
export function themeColorNames(source, selector) {
  const start = source.indexOf(`${selector} {`);
  assert.notEqual(start, -1, `no block for ${selector}`);
  const body = source.slice(start, source.indexOf("}", start));
  return [...body.matchAll(/--color-([a-z-]+):/gi)].map(([, name]) => name);
}

const MINIMUM = 4.5;
const SURFACES = ["bg", "surface", "surface-raised", "bg-glow-center", "bg-glow-mid"];
const TEXTS = ["text", "text-soft", "text-muted", "accent", "warning", "success", "danger"];
const THEMES = {
  dark: '[data-theme="dark"]',
  light: '[data-theme="light"]',
};

for (const [theme, selector] of Object.entries(THEMES)) {
  const colors = themeColors(css, selector);

  test(`${theme}: every text color reads on every surface`, () => {
    for (const text of TEXTS) {
      for (const surface of SURFACES) {
        assert.ok(colors[text] && colors[surface], `${theme} lacks --color-${text} or --color-${surface}`);
        const ratio = contrast(colors[text], colors[surface]);
        assert.ok(ratio >= MINIMUM, `${theme}: --color-${text} on --color-${surface} is ${ratio.toFixed(2)}:1`);
      }
    }
  });

  test(`${theme}: text on the accent reads`, () => {
    const ratio = contrast(colors["on-accent"], colors.accent);
    assert.ok(ratio >= MINIMUM, `${theme}: --color-on-accent on --color-accent is ${ratio.toFixed(2)}:1`);
  });
}

test("the light theme sets every color the dark one sets", () => {
  const light = new Set(themeColorNames(css, THEMES.light));
  const missing = themeColorNames(css, THEMES.dark).filter((name) => !light.has(name));
  assert.deepEqual(missing, []);
});

test("the contrast formula matches WCAG's reference values", () => {
  assert.equal(contrast("#000000", "#ffffff").toFixed(2), "21.00");
  assert.equal(contrast("#777777", "#ffffff").toFixed(2), "4.48");
});

test("the dark theme keeps the mockups' values", () => {
  const dark = themeColors(css, THEMES.dark);
  assert.deepEqual(
    [dark.bg, dark.surface, dark["surface-raised"], dark.accent, dark.text, dark["text-muted"], dark.warning, dark.success],
    ["#03080c", "#061520", "#0a1e2a", "#6fd3f2", "#d8eef6", "#7fa2b0", "#ffb25c", "#6fe3b0"],
  );
});
