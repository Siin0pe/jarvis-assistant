import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { ENTER_MS } from "../approval/card";
import { THEME_TOKENS } from "../function-window/host";
import { GAP, KEY_STEP } from "../function-window/place";
import { STATUS_FADE_MS } from "../fullscreen/panels/motion";
import { WORD_FADE_MS } from "../fullscreen/answer/reveal";
import { FADE_MS } from "../orb/motion";
import { LEADING_BODY, TARGET_INLINE } from "../fullscreen/answer/size";
import { SIZES, followUnit, sized, unit } from "./scale";

const shell = fileURLToPath(new URL("../../..", import.meta.url));
const plugins = join(shell, "../../plugins");

function files(dir: string): string[] {
  return readdirSync(dir, { recursive: true, encoding: "utf8" })
    .filter((name) => /\.(svelte|css|ts)$/.test(name))
    .map((name) => join(dir, name));
}

const tokensFile = join(shell, "src/lib/design/tokens.css");
const tokens = readFileSync(tokensFile, "utf8");
// Named with `/` on every system: the tests match folders by name.
const sources = [
  ...files(join(shell, "src")),
  ...readdirSync(plugins, { withFileTypes: true })
    .filter((plugin) => plugin.isDirectory() && existsSync(join(plugins, plugin.name, "window")))
    .flatMap((plugin) => files(join(plugins, plugin.name, "window"))),
].map((file) => ({ file, name: relative(shell, file).split(sep).join("/"), css: readFileSync(file, "utf8") }));

/** The value `tokens.css` gives `token`. */
function declaration(token: string): string | undefined {
  return new RegExp(`${token}:\\s*([^;]+);`).exec(tokens)?.[1];
}

/** The values of the tokens `--<family>-*`, by the end of their name. */
function scale(family: string): Record<string, string> {
  return Object.fromEntries(
    [...tokens.matchAll(new RegExp(`--${family}-([a-z0-9]+):\\s*([^;]+);`, "g"))].map((m) => [m[1], m[2]]),
  );
}

describe("the design scale", () => {
  it("has five text sizes, each with its floor", () => {
    expect(scale("text")).toEqual({
      small: "max(12px, 12 * var(--p))",
      body: "max(13px, 14 * var(--p))",
      heading: "max(15px, 17 * var(--p))",
      subtitle: "max(18px, 21 * var(--p))",
      title: "max(23px, 28 * var(--p))",
    });
  });

  it("has seven spaces on a 4 px grid, and the screen's margins", () => {
    expect(scale("space")).toEqual(
      Object.fromEntries([4, 8, 12, 16, 24, 32, 48].map((n) => [`${n}`, `calc(${n} * var(--p))`])),
    );
    expect(scale("edge")).toEqual({ x: "calc(56 * var(--p))", y: "calc(36 * var(--p))" });
  });

  it("has click targets of 40, 32 and 24 px, and icons of 18 and 14", () => {
    expect(scale("target")).toEqual({
      min: "max(34px, 40 * var(--p))",
      compact: "max(28px, 32 * var(--p))",
      inline: "24px",
    });
    expect(declaration("--icon")).toBe("max(16px, 18 * var(--p))");
    expect(declaration("--icon-small")).toBe("max(12px, 14 * var(--p))");
  });

  it("follows the window: 1 at 1440×900, a third up and a half down, 0.8 at least", () => {
    expect(unit(1440, 900)).toBe(1);
    expect(unit(1920, 1080)).toBeCloseTo(1.067, 3);
    expect(unit(1280, 800)).toBeCloseTo(0.944, 3);
    expect(unit(960, 600)).toBeCloseTo(0.833, 3);
    expect(unit(320, 200)).toBe(0.8);
    // The narrower side decides.
    expect(unit(2880, 900)).toBe(1);
  });

  it("writes the unit on the window's root, then at each resize", () => {
    const written: string[] = [];
    let resize = (): void => {};
    const view = {
      innerWidth: 1440,
      innerHeight: 900,
      document: { documentElement: { style: { setProperty: (name: string, value: string) => written.push(`${name}: ${value}`) } } },
      addEventListener: (_: string, listener: () => void) => (resize = listener),
    };
    followUnit(view as unknown as Window);
    view.innerWidth = 320;
    view.innerHeight = 200;
    resize();
    expect(written).toEqual(["--p: 1px", "--p: 0.8px"]);
  });

  it("reads the unit from the area it is given, as the orb's window its screen", () => {
    const written: string[] = [];
    const view = {
      innerWidth: 96,
      innerHeight: 96,
      document: { documentElement: { style: { setProperty: (name: string, value: string) => written.push(`${name}: ${value}`) } } },
      addEventListener: () => {},
    };
    followUnit(view as unknown as Window, () => ({ width: 1440, height: 900 }));
    expect(written).toEqual(["--p: 1px"]);
  });

  // A function's page gets these values: a size that read the viewport would
  // be measured on its own frame.
  it("reads no viewport nor container in a token", () => {
    const sizes = [...tokens.matchAll(/--(?:text|space|target|icon|edge|width)[a-z0-9-]*:\s*([^;]+);/g)].map((m) => m[1]);
    expect(sizes.filter((value) => /\d(?:v[a-z]+|cq[a-z]+|%|r?em)/.test(value))).toEqual([]);
  });

  it("copies no size nor duration into the code that differs from the sheet", () => {
    for (const [token, { size, floor }] of Object.entries(SIZES)) {
      const written = floor > 0 ? `max(${floor}px, ${size} * var(--p))` : `calc(${size} * var(--p))`;
      expect(declaration(token), token).toBe(written);
    }
    expect([declaration("--leading-body"), declaration("--target-inline")]).toEqual([
      `${LEADING_BODY}`,
      `${TARGET_INLINE}px`,
    ]);
    expect(sized("--text-body", 2)).toBe(28);
    expect(sized("--text-body", 0.5)).toBe(13);
    expect([GAP, KEY_STEP].map((n) => `calc(${n} * var(--p))`)).toEqual([
      declaration("--space-12"),
      declaration("--space-16"),
    ]);
    const ms = (token: string) => Number.parseFloat(declaration(token) ?? "") * 1000;
    expect(ms("--duration-enter")).toBe(ENTER_MS);
    expect(ms("--duration-fade")).toBe(FADE_MS);
    expect([ms("--duration-word"), ms("--duration-word")]).toEqual([WORD_FADE_MS, STATUS_FADE_MS]);
  });

  it("copies the HUD's button and field into the kit of a function's page", () => {
    // A component's `<style>`, or the whole sheet.
    const read = (path: string) => {
      const source = readFileSync(join(shell, path), "utf8");
      return (/<style>([\s\S]*)<\/style>/.exec(source)?.[1] ?? source).replace(/\/\*[\s\S]*?\*\//g, "");
    };
    /** The value `property` takes in the blocks of `selector`, the last one winning. */
    const value = (css: string, selector: string, property: string) =>
      [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)]
        .filter(([, head]) => head.split(",").some((part) => part.trim() === selector))
        .flatMap(([, , body]) => [...body.matchAll(new RegExp(`(?<![-\\w])${property}:\\s*([^;]+);`, "g"))])
        .at(-1)?.[1];
    const kit = read("src/lib/function-window/kit.css");
    const button = read("src/lib/ui/Button.svelte");
    const field = read("src/lib/design/base.css");
    // The kit's buttons, plain and primary, are the HUD's compact ones, and
    // write their text in the body's role.
    for (const selector of ["button", "button.primary"]) {
      expect(value(kit, selector, "font-size") ?? value(kit, "button", "font-size"), selector).toBe(
        value(field, ".text-body", "font-size"),
      );
    }
    for (const property of ["min-height", "padding"]) {
      expect(value(kit, "button", property), property).toBe(value(button, ".compact", property));
    }
    for (const property of ["min-height", "padding"]) {
      expect(value(kit, "button.primary", property), property).toBeUndefined();
    }
    for (const property of ["min-width", "min-height", "padding", "color", "font-family", "letter-spacing"]) {
      expect(value(kit, "button.quiet", property), property).toBe(value(button, ".quiet", property));
    }
    for (const property of ["min-height", "padding", "font", "border", "background"]) {
      expect(value(kit, "input", property), property).toBe(value(field, ".hud-field-box", property));
    }
  });

  // The line's opacity is its disabled look: a muted colour under it would
  // dim a draft twice.
  it("dims a disabled main entry once, its text in its own colour", () => {
    const base = readFileSync(join(shell, "src/lib/design/base.css"), "utf8");
    const block = /\.hud-field-box\.line:disabled\s*\{([^}]*)\}/.exec(base)?.[1];
    expect(block).toContain("color: var(--color-text);");
    expect(block).toContain("opacity: var(--opacity-disabled);");
  });

  // A `var()` of a token that does not exist drops its declaration silently.
  it("names only tokens that exist, in the HUD and in the functions' windows", () => {
    const declarations = (css: string) => [...css.matchAll(/(--[a-z0-9-]+):/g)].map((m) => m[1]);
    const declared = new Set(declarations(tokens));
    const families =
      "text|space|edge|width|size|tracking|color|clip|chamfer|bracket|shadow|leading|font|weight|duration|ease|stroke|radius|target|focus|opacity|icon|field|control|switch|layer";
    const used = new RegExp(`var\\(\\s*(--(?:${families})-[a-z0-9-]+)(?=[\\s,)])`, "g");
    // A component may declare its own (`--clip-card`), in the same file.
    const unknown = sources.flatMap(({ name, css }) => {
      const own = new Set(declarations(css));
      return [...css.matchAll(used)]
        .filter((m) => !declared.has(m[1]) && !own.has(m[1]))
        .map((m) => `${name}: ${m[1]}`);
    });
    expect(unknown).toEqual([]);
    expect(THEME_TOKENS.filter((token) => !declared.has(token))).toEqual([]);
  });

  // One dialog: its Escape, its focus and the approval card are answered once.
  it("writes no dialog element but the HUD's one", () => {
    const holding = sources
      .filter(({ name, css }) => name.endsWith(".svelte") && /^\s*<dialog[\s>]/m.test(css))
      .map(({ name }) => name);
    expect(holding).toEqual(["src/lib/ui/Dialog.svelte"]);
  });

  // A fixed veil stays dark in the light theme.
  it("veils every dialog in the colour of the theme", () => {
    expect(tokens.match(/--color-backdrop:[^;]+;/g)).toEqual([
      "--color-backdrop: color-mix(in srgb, var(--color-bg) 82%, transparent);",
    ]);
    const veils = sources.flatMap(({ name, css }) =>
      [...css.replace(/\/\*[\s\S]*?\*\//g, "").matchAll(/::backdrop\s*\{([^}]*)\}/g)].map((m) => ({
        name,
        background: /background(?:-color)?:\s*([^;]+);/.exec(m[1])?.[1],
      })),
    );
    expect(veils.length).toBeGreaterThan(0);
    expect(veils.filter((veil) => veil.background !== "var(--color-backdrop)")).toEqual([]);
  });

  it("reads every named value somewhere in the HUD or in a function's sheet", () => {
    const declared = new Set([...tokens.matchAll(/(--[a-z0-9-]+):/g)].map((m) => m[1]));
    const stripped = (text: string) => text.replace(/\/\*[\s\S]*?\*\//g, "");
    const usesVar = /var\(\s*(--[a-z0-9-]+)(?=[\s,)])/g;
    const quotedName = /["'`](--[a-z0-9-]+)["'`]/g;
    const read = new Set<string>();
    for (const { file, name, css } of sources) {
      // Demo pages and specimen boards are not shipped; tests do not count as readers.
      if (name.endsWith(".test.ts") || name.startsWith("src/lib/demo/") || name.startsWith("src/lib/design/specimen/")) {
        continue;
      }
      const text = stripped(css);
      for (const match of text.matchAll(usesVar)) read.add(match[1]);
      // A token a function's page reads is named in `THEME_TOKENS` (`host.ts`).
      if (file !== tokensFile) for (const match of text.matchAll(quotedName)) read.add(match[1]);
    }
    expect([...declared].filter((token) => !read.has(token))).toEqual([]);
  });

  it("keeps the frame's edge when the system forces its colors", () => {
    const base = readFileSync(join(shell, "src/lib/design/base.css"), "utf8");
    const forced = base.slice(base.indexOf("@media (forced-colors: active)"));
    expect(forced).toMatch(/\.frame-glass::before,\s*\.frame-window::before \{[^}]*solid CanvasText;/);
    expect(forced).toMatch(/\.frame-cut::before \{\s*background: CanvasText;/);
    expect(forced).toMatch(/\.frame-cut::after \{\s*background: Canvas;/);
    // The opaque ground is a gradient, which forced colours keep.
    expect(tokens).toMatch(/@media \(forced-colors: active\) \{[^}]*--panel-solid: Canvas;/);
  });

  // A component takes a frame's class instead of drawing its own.
  it("draws the cut corners and the glass in base.css alone", () => {
    const drawn = sources
      .filter(({ file, name }) => file !== tokensFile && !name.endsWith("design/base.css") && !name.endsWith(".test.ts"))
      .filter(({ css }) => /var\(--(clip-chamfer-lg|color-panel-glass)\)/.test(css))
      .map(({ name }) => name);
    expect(drawn).toEqual([]);
  });

  // Its `*` rule reaches every element of the HUD's pages: a component's own
  // copy adds nothing. A plugin's frame does not load it: not held here.
  it("stops motion for the system's preference in base.css alone", () => {
    const written = sources
      .filter(({ name }) => name.startsWith("src/") && name !== "src/lib/function-window/kit.css")
      .filter(({ name }) => !name.endsWith(".test.ts"))
      .filter(({ css }) => /@media[^{]*prefers-reduced-motion/.test(css))
      .map(({ name }) => name);
    expect(written).toEqual(["src/lib/design/base.css"]);
  });

  it("writes no text size outside the tokens", () => {
    const literal = /(?<![-\w])font(?:-size)?\s*:[^;{}]*?\d(?:px|rem)\b/g;
    const written = sources
      .filter(({ file }) => file !== tokensFile && !file.endsWith(".test.ts"))
      .flatMap(({ name, css }) => [...css.matchAll(literal)].map((m) => `${name}: ${m[0]}`));
    expect(written).toEqual([]);
  });

  // One style per role: a component takes `base.css`'s class, so a text of the
  // same role reads the same everywhere. `line-height: 0` boxes a drawing.
  it("writes no size, weight nor line height of text in a component", () => {
    const written = sources
      .filter(({ name }) => name.startsWith("src/") && name.endsWith(".svelte"))
      .filter(({ name }) => !name.startsWith("src/lib/demo/") && !name.startsWith("src/lib/design/specimen/"))
      .flatMap(({ name, css }) =>
        [...(/<style>([\s\S]*)<\/style>/.exec(css)?.[1] ?? "").replace(/\/\*[\s\S]*?\*\//g, "").matchAll(
          /(?<![-\w])(font|font-size|font-weight|line-height):\s*([^;}]+)[;}]/g,
        )]
          .filter((m) => m[2].trim() !== "inherit" && !(m[1] === "line-height" && m[2].trim() === "0"))
          .map((m) => `${name}: ${m[0]}`),
      );
    expect(written).toEqual([]);
  });

  it("has a named width for a card, a message, reading, a page and the columns, narrow ones too", () => {
    const sized = (n: number) => `calc(${n} * var(--p))`;
    expect(Object.fromEntries([...tokens.matchAll(/--width-([a-z-]+):\s*([^;]+);/g)].map((m) => [m[1], m[2]]))).toEqual({
      // The orb's window takes the unit's widths, without the floors.
      "card-unit": sized(384),
      "notice-unit": sized(340),
      card: "max(348px, var(--width-card-unit))",
      notice: "max(300px, var(--width-notice-unit))",
      prose: sized(640),
      page: sized(1200),
      nav: sized(240),
      list: sized(340),
      "nav-narrow": sized(200),
      "list-narrow": sized(270),
    });
  });

  // `calc()` and `max()` included: a size is a token, or follows one.
  it("sizes every text with a token", () => {
    const written = sources
      .filter(({ file }) => file !== tokensFile && !file.endsWith(".test.ts"))
      .flatMap(({ name, css }) =>
        [...css.replace(/\/\*[\s\S]*?\*\//g, "").matchAll(/(?<![-\w])font-size:\s*([^;}]+)[;}]/g)]
          .filter((m) => !/^(var\(--text-[a-z]+\)|var\(--size\)|inherit)$/.test(m[1].trim()))
          .map((m) => `${name}: ${m[1]}`),
      );
    expect(written).toEqual([]);
  });
});
