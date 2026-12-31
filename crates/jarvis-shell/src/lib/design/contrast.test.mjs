// Checks the text colors and the full screen's corner icons of both
// themes of tokens.css against WCAG 2.2's contrast minimum (1.4.3, 4.5:1 for
// normal text; 1.4.11, 3:1 for an icon at rest; ENF-07), on every surface.
// Run: node --test crates/jarvis-shell/src/lib/design/contrast.test.mjs
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const css = readFileSync(new URL("./tokens.css", import.meta.url), "utf8");

/** The body of the first block whose selector ends with `selector`. */
function themeBlock(selector) {
  const start = css.indexOf(`${selector} {`);
  assert.notEqual(start, -1, `no block for ${selector}`);
  return css.slice(start, css.indexOf("}", start));
}

/** The `--color-*: #hex` declarations of a theme. */
function themeColors(selector) {
  const colors = {};
  for (const [, name, hex] of themeBlock(selector).matchAll(/--color-([a-z-]+):\s*(#[0-9a-f]{6})\s*;/gi)) {
    colors[name] = hex;
  }
  return colors;
}

/** The names of every `--color-*` declaration of a theme, whatever its value. */
function themeColorNames(selector) {
  return [...themeBlock(selector).matchAll(/--color-([a-z-]+):/gi)].map(([, name]) => name);
}

/** WCAG 2.2 relative luminance of a `#rrggbb` color. */
function luminance(hex) {
  const channels = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
  const [r, g, b] = channels.map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** WCAG 2.2 contrast ratio of two `#rrggbb` colors. */
function contrast(a, b) {
  const [light, dark] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (light + 0.05) / (dark + 0.05);
}

/** The channels of a `#rrggbb` color. */
function channels(hex) {
  return [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
}

/** `foreground` at `alpha` over `background`: what `rgb(r g b / alpha)` renders. */
function blend(foreground, background, alpha) {
  const [fg, bg] = [channels(foreground), channels(background)];
  return `#${fg
    .map((channel, i) => Math.round(channel * alpha + bg[i] * (1 - alpha)).toString(16).padStart(2, "0"))
    .join("")}`;
}

const MINIMUM = 4.5;
const ICON_MINIMUM = 3;
const SURFACES = ["bg", "surface", "surface-raised", "bg-glow-center", "bg-glow-mid"];
const TEXTS = ["text", "text-soft", "text-muted", "accent", "warning", "success", "danger"];
const THEMES = {
  dark: '[data-theme="dark"]',
  light: '[data-theme="light"]',
};

/** A `rgb(r g b / alpha)` declaration of a theme, as a hex color and its alpha. */
function veil(selector, name) {
  const found = new RegExp(`--color-${name}:\\s*rgb\\((\\d+) (\\d+) (\\d+) / ([0-9.]+)\\)\\s*;`).exec(themeBlock(selector));
  assert.ok(found, `${selector} lacks --color-${name}`);
  const [, r, g, b, alpha] = found;
  const hex = `#${[r, g, b].map((c) => Number(c).toString(16).padStart(2, "0")).join("")}`;
  return { hex, alpha: Number(alpha) };
}

/** The alpha of the accent in the glow of the core's disc (`--shadow-glow`). */
const coreGlow = /--shadow-glow:[^;]*var\(--color-accent-rgb\) \/ ([0-9.]+)\)/.exec(css);

/** The accent's opacity for the full screen's corner actions at rest. */
const iconRest = /--icon-rest-alpha:\s*([0-9.]+)\s*;/.exec(css);

for (const [theme, selector] of Object.entries(THEMES)) {
  const colors = themeColors(selector);

  test(`${theme}: every text color reads on every surface`, () => {
    for (const text of TEXTS) {
      for (const surface of SURFACES) {
        assert.ok(colors[text] && colors[surface], `${theme} lacks --color-${text} or --color-${surface}`);
        const ratio = contrast(colors[text], colors[surface]);
        assert.ok(ratio >= MINIMUM, `${theme}: --color-${text} on --color-${surface} is ${ratio.toFixed(2)}:1`);
      }
    }
  });

  test(`${theme}: every text color reads on the glass, the core behind it`, () => {
    // Behind a glass panel: the backdrop, and the core's glow. Where the rings
    // would reach, the panel is opaque (`fullscreen/stage.ts`).
    assert.ok(coreGlow, "tokens.css lacks the core's glow");
    const glass = veil(selector, "panel-glass");
    const behind = SURFACES.map((surface) => [`--color-${surface}`, colors[surface]]);
    behind.push(["the core's glow", blend(colors.accent, colors["bg-glow-center"], Number(coreGlow[1]))]);
    for (const [name, ground] of behind) {
      const panel = blend(glass.hex, ground, glass.alpha);
      for (const text of TEXTS) {
        const ratio = contrast(colors[text], panel);
        assert.ok(ratio >= MINIMUM, `${theme}: --color-${text} on the glass over ${name} is ${ratio.toFixed(2)}:1`);
      }
    }
  });

  test(`${theme}: every text color reads on the opaque frames`, () => {
    // `--panel-solid`: the scrim over the background.
    const scrim = veil(selector, "scrim");
    const solid = blend(scrim.hex, colors.bg, scrim.alpha);
    for (const text of TEXTS) {
      const ratio = contrast(colors[text], solid);
      assert.ok(ratio >= MINIMUM, `${theme}: --color-${text} on an opaque frame is ${ratio.toFixed(2)}:1`);
    }
  });

  test(`${theme}: a corner action reads at rest, and lit on hover or focus`, () => {
    assert.ok(iconRest, "tokens.css lacks --icon-rest-alpha");
    const alpha = Number(iconRest[1]);
    for (const surface of SURFACES) {
      const rest = contrast(blend(colors.accent, colors[surface], alpha), colors[surface]);
      assert.ok(
        rest >= ICON_MINIMUM,
        `${theme}: the corner icon on --color-${surface} is ${rest.toFixed(2)}:1 at rest`,
      );
      const lit = contrast(colors.accent, colors[surface]);
      assert.ok(lit >= MINIMUM, `${theme}: the corner icon on --color-${surface} is ${lit.toFixed(2)}:1 lit`);
    }
  });

  test(`${theme}: text on the accent, and on a filled success or danger, reads`, () => {
    // A tool's held permission is filled with the accent, the success or the danger colour.
    for (const fill of ["accent", "success", "danger"]) {
      const ratio = contrast(colors["on-accent"], colors[fill]);
      assert.ok(ratio >= MINIMUM, `${theme}: --color-on-accent on --color-${fill} is ${ratio.toFixed(2)}:1`);
    }
  });
}

test("the onboarding journey draws both themes from the tokens, never a colour of its own", () => {
  // Every text color it names is one of `TEXTS`, checked on every surface
  // above in both themes; a literal here would escape that check.
  const source = readFileSync(new URL("../screens/Journey.svelte", import.meta.url), "utf8");
  const style = /<style>([\s\S]*?)<\/style>/.exec(source)?.[1] ?? "";
  assert.ok(style.includes("var(--color-"), "the journey's style names no color token");
  assert.doesNotMatch(style, /#[0-9a-f]{3,8}\b|rgba?\(|hsla?\(|color-mix\(/i);
});

test("the light theme sets every color the dark one sets", () => {
  const light = new Set(themeColorNames(THEMES.light));
  const missing = themeColorNames(THEMES.dark).filter((name) => !light.has(name));
  assert.deepEqual(missing, []);
});

test("the contrast formula matches WCAG's reference values", () => {
  assert.equal(contrast("#000000", "#ffffff").toFixed(2), "21.00");
  assert.equal(contrast("#777777", "#ffffff").toFixed(2), "4.48");
});

test("the dark theme keeps the mockups' values", () => {
  const dark = themeColors(THEMES.dark);
  assert.deepEqual(
    [dark.bg, dark.surface, dark["surface-raised"], dark.accent, dark.text, dark["text-muted"], dark.warning, dark.success],
    ["#03080c", "#061520", "#0a1e2a", "#6fd3f2", "#d8eef6", "#7fa2b0", "#ffb25c", "#6fe3b0"],
  );
});
