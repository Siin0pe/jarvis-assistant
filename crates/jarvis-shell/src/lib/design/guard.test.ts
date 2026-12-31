// @vitest-environment node
// What the HUD's linters refuse (JAR-847): one faulty example for each rule,
// read with the shipped configurations.
import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { ESLint } from "eslint";
import stylelint from "stylelint";
import { describe, expect, it } from "vitest";

const shell = fileURLToPath(new URL("../../..", import.meta.url));

/** The rules that refuse `code`, read as the file `path`. */
async function markup(code: string, path = "src/lib/screens/Foo.svelte"): Promise<string[]> {
  const eslint = new ESLint({
    cwd: shell,
    // The example is no file of the project: no type is read.
    overrideConfig: {
      languageOptions: { parserOptions: { projectService: false } },
      rules: { "@typescript-eslint/switch-exhaustiveness-check": "off" },
    },
  });
  const [result] = await eslint.lintText(code, { filePath: join(shell, path) });
  return result.messages.map((message) => message.ruleId ?? message.message);
}

/** The rules that refuse the style sheet `code`. */
async function sheet(code: string, path = "src/lib/screens/foo.css"): Promise<string[]> {
  const { results } = await stylelint.lint({
    code,
    codeFilename: join(shell, path),
    configFile: join(shell, "stylelint.config.mjs"),
  });
  return results.flatMap((result) => [
    ...result.warnings.map((warning) => warning.rule),
    ...result.invalidOptionWarnings.map((warning) => warning.text),
  ]);
}

const strict = "scale-unlimited/declaration-strict-value";

describe("the HUD's markup", () => {
  it.each(["button", "input", "select", "textarea", "dialog", "svg"])(
    "writes no <%s> outside the components",
    async (element) => {
      // An input takes no closing tag.
      const code = element === "input" ? "<input />" : `<${element}></${element}>`;
      expect(await markup(code)).toContain("svelte/no-restricted-html-elements");
      expect(await markup(code, "src/lib/ui/Foo.svelte")).toEqual([]);
    },
  );

  it.each([
    'style:width="12px"',
    'style:width={"12px"}',
    "style:width={`12px`}",
    'style:z-index="3"',
    "style:z-index={3}",
    'style:color="red"',
    'style:width={n ? "50%" : null}',
    "style:top={n ? `${n}px` : '3px'}",
    'style={"color: rgb(1 2 3)"}',
    'style="top: 3px; left: {n}px"',
    'style="margin-top: -3px; left: {n}px"',
    "style:transform={n ? `translateX(-14px)` : null}",
    "style={`color: oklch(0.5 0.1 20)`}",
    "style={`width: 12PX`}",
    "style:top={-3}",
    "style:z-index={n ? -1 : null}",
    'style:width={n ? (n > 1 ? "50%" : null) : null}',
    'style:width={n ?? "50%"}',
  ])("writes no hard value in %s", async (attribute) => {
    expect(await markup(`<p ${attribute}>a</p>`)).toContain("no-restricted-syntax");
    expect(await markup(`<p ${attribute}>a</p>`, "src/lib/ui/Foo.svelte")).toContain("no-restricted-syntax");
  });

  it.each([
    'style:width="{n}px"',
    'style:margin="0"',
    "style:opacity={n === 1 ? 0 : null}",
    "style:transform={n ? `translateY(${n}px)` : null}",
    "style:transform={slide(-1, n)}",
    "style:margin-top={`calc(var(--space-8) * ${-n})`}",
  ])("accepts %s", async (attribute) => {
    expect(await markup(`<p ${attribute}>a</p>`)).toEqual([]);
  });

  it('writes no control as a <svelte:element> outside the components', async () => {
    for (const code of [
      '<svelte:element this="button"></svelte:element>',
      '<svelte:element this={"input"}></svelte:element>',
      '<svelte:element this={n ? "a" : "button"}></svelte:element>',
    ]) {
      expect(await markup(code)).toContain("no-restricted-syntax");
      expect(await markup(code, "src/lib/ui/Foo.svelte")).toEqual([]);
    }
    expect(await markup('<svelte:element this="div"></svelte:element>')).toEqual([]);
  });

  it("keeps no disabled rule that no longer serves", async () => {
    expect(await markup("<script>\n  // eslint-disable-next-line no-debugger -- old\n  let a;\n</script>")).toContainEqual(
      expect.stringContaining("Unused eslint-disable"),
    );
    expect(await markup("<!-- eslint-disable-next-line svelte/no-at-html-tags -- old -->\n<p>a</p>")).toContain(
      "svelte/comment-directive",
    );
    expect(await markup("<!-- svelte-ignore a11y_no_noninteractive_tabindex (old) -->\n<p>a</p>")).toContain(
      "svelte/no-unused-svelte-ignore",
    );
  });
});

describe("the HUD's styles", () => {
  it.each([
    ["a colour in hexadecimal", "color: #fff", "color-no-hex"],
    ["a named colour", "border: var(--a) solid red", "color-named"],
    ["a colour function", "background: linear-gradient(rgb(1 2 3), var(--a))", "function-disallowed-list"],
    ["a space", "margin: var(--space-8) 3px", strict],
    ["a space in units", "top: calc(120 * var(--p))", strict],
    ["a term added to a token", "width: calc(var(--a) + 3px)", strict],
    ["a fallback", "width: var(--a, 3px)", strict],
    ["a width", "grid-template-columns: 200px 1fr", strict],
    ["a stroke", "border: 1px solid var(--color-line)", strict],
    ["a shadow", "box-shadow: var(--a), inset 0 0 0 1px var(--b)", strict],
    ["a duration", "transition: opacity 0.2s", strict],
    ["a layer", "z-index: 3", strict],
    ["a line height", "line-height: 1.4", strict],
    ["a custom property's size", "--gap: 12px", "declaration-property-value-disallowed-list"],
    ["a custom property's number", "--layer: 3", "declaration-property-value-disallowed-list"],
    ["a custom property's other unit", "--gap: 100dvh", "declaration-property-value-disallowed-list"],
    ["a custom property's unit in capitals", "--gap: 3PT", "declaration-property-value-disallowed-list"],
    ["a colour function in capitals", "--ink: RGB(1 2 3)", "function-disallowed-list"],
    ["a colour in a space", "--ink: color(srgb 1 0 0)", "function-disallowed-list"],
    ["a column's rule", "column-rule: 3px solid var(--a)", strict],
    ["a grid's tracks", "grid: auto-flow 200px / 1fr", strict],
    ["a scroll margin", "scroll-margin-top: 8px", strict],
    ["a text's stroke", "-webkit-text-stroke: 1px var(--a)", strict],
    ["an underline's stroke", "text-decoration: underline 3px", strict],
    ["a word space", "word-spacing: 3px", strict],
  ])("refuses %s", async (_, declaration, rule) => {
    expect(await sheet(`a { ${declaration}; }`)).toContain(rule);
  });

  it.each([
    "margin: 0 auto",
    "--shift: 0",
    "--turn: 45deg",
    "transition: visibility 0s var(--a)",
    'grid-template-areas: "nav main"',
    "text-decoration: underline",
    "width: 100%",
    "grid-template-columns: minmax(0, 1fr) auto",
    "width: min(var(--a), calc(100vw - 2 * var(--b)))",
    "height: clamp(var(--a), var(--b) / 2, max(var(--c), var(--d)))",
    "margin-right: calc(-1 * (var(--a) - var(--b)) / 2)",
    "transform: translateX(-50%) rotate(45deg)",
    "--line: calc(var(--leading-body) * var(--text-body))",
  ])("accepts %s", async (declaration) => {
    expect(await sheet(`a { ${declaration}; }`)).toEqual([]);
  });

  it("reads the plugin windows' sheets", async () => {
    const { scripts } = JSON.parse(readFileSync(join(shell, "package.json"), "utf8"));
    expect(scripts.lint).toContain('"../../plugins/*/window/*.css"');
    expect(await sheet("a { width: 3px; }", "../../plugins/foo/window/foo.css")).toContain(strict);
  });

  it("reads a component's style and its style attribute", async () => {
    expect(await sheet("<style>\n  a { width: 3px; }\n</style>", "src/lib/ui/Foo.svelte")).toContain(strict);
    expect(await sheet('<p style="width: 3px">a</p>', "src/lib/ui/Foo.svelte")).toContain(strict);
  });

  it("keeps no disabled rule without its reason, nor one that no longer serves", async () => {
    const off = (comment: string, value: string) => `a {\n  /* ${comment} */\n  width: ${value};\n}`;
    const disable = `stylelint-disable-next-line ${strict}`;
    expect(await sheet(off(`${disable} -- the mockup's own`, "3px"))).toEqual([]);
    expect(await sheet(off(disable, "3px"))).toContain("--report-descriptionless-disables");
    expect(await sheet(off(`${disable} -- old`, "0"))).toContain("--report-needless-disables");
  });
});

// Neither linter asks a reason of ESLint's or Svelte's comments, and a comment
// that turns every rule off would turn off one that did.
describe("a disabled rule", () => {
  const reason: Record<string, RegExp> = {
    "eslint-disable": /\s--\s+\S/,
    "stylelint-disable": /\s--\s+\S/,
    "svelte-ignore": /^svelte-ignore[\w-]*\s+[\w-]+(\s*,\s*[\w-]+)*\s*\([^)]*\S/,
  };
  const closers: Record<string, string> = { "//": "\n", "/*": "*/", "<!--": "-->" };
  // Each comment that starts with a directive, read up to its end.
  const unexplained = (source: string) =>
    [...source.matchAll(/(\/\/|\/\*|<!--)\s*(eslint-disable|stylelint-disable|svelte-ignore)/g)].flatMap((found) => {
      const [opening, opener, directive] = found;
      const start = found.index + opening.length - directive.length;
      const end = source.indexOf(closers[opener], start);
      const comment = source.slice(start, end === -1 ? source.length : end);
      return reason[directive].test(comment) ? [] : [comment.trim()];
    });

  it("says why, in its comment", () => {
    expect(unexplained(`// ${"eslint-disable"}-next-line no-debugger`)).toHaveLength(1);
    expect(unexplained(`<!-- ${"svelte-ignore"} a11y_autofocus -->`)).toHaveLength(1);
    expect(unexplained(`/*\n ${"eslint-disable"} no-debugger\n*/`)).toHaveLength(1);
    expect(unexplained(`<!--\n ${"svelte-ignore"} a11y_autofocus\n--> <p>(a)</p>`)).toHaveLength(1);
    expect(unexplained(`// ${"svelte-ignore"} state_referenced_locally (a copy)`)).toEqual([]);

    const src = join(shell, "src");
    expect(existsSync(src)).toBe(true);
    const found = readdirSync(src, { recursive: true, encoding: "utf8" })
      .filter((name) => /\.(svelte|css|ts)$/.test(name))
      .flatMap((name) => {
        const file = join(src, name);
        return unexplained(readFileSync(file, "utf8")).map((line) => `${relative(shell, file).split(sep).join("/")}: ${line}`);
      });
    expect(found).toEqual([]);
  });
});
