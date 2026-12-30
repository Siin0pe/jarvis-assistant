import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { THEME_TOKENS } from "../function-window/host";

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

/** The values of the tokens `--<family>-*`, by the end of their name. */
function scale(family: string): Record<string, string> {
  return Object.fromEntries(
    [...tokens.matchAll(new RegExp(`--${family}-([a-z0-9]+):\\s*([^;]+);`, "g"))].map((m) => [m[1], m[2]]),
  );
}

describe("the design scale", () => {
  it("has seven text sizes", () => {
    expect(scale("text")).toEqual({
      micro: "12px",
      small: "14px",
      body: "16px",
      heading: "20px",
      title: "28px",
      display: "44px",
      clock: "57px",
    });
  });

  it("has eight spaces on a 4 px grid", () => {
    expect(scale("space")).toEqual(Object.fromEntries([4, 8, 12, 16, 24, 32, 48, 64].map((n) => [`${n}`, `${n}px`])));
  });

  // A `var()` of a token that does not exist drops its declaration silently.
  it("names only tokens that exist, in the HUD and in the functions' windows", () => {
    const declarations = (css: string) => [...css.matchAll(/(--[a-z0-9-]+):/g)].map((m) => m[1]);
    const declared = new Set(declarations(tokens));
    const families =
      "text|space|tracking|color|clip|chamfer|bracket|shadow|leading|font|weight|duration|ease|stroke|radius|target|focus|opacity|icon|field|control|switch|layer";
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
    expect(forced).toMatch(/\.chamfered::before \{\s*background: CanvasText;/);
    expect(forced).toMatch(/\.chamfered::after \{\s*background: Canvas;/);
  });

  it("writes no text size outside the tokens", () => {
    const literal = /(?<![-\w])font(?:-size)?\s*:[^;{}]*?\d(?:px|rem)\b/g;
    const written = sources
      .filter(({ file }) => file !== tokensFile && !file.endsWith(".test.ts"))
      .flatMap(({ name, css }) => [...css.matchAll(literal)].map((m) => `${name}: ${m[0]}`));
    expect(written).toEqual([]);
  });
});
