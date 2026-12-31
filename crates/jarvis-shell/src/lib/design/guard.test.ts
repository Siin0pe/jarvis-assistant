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

  it("writes no hard value in a style directive", async () => {
    expect(await markup('<p style:width="12px">a</p>')).toContain("no-restricted-syntax");
    expect(await markup('<p style:width="{n}px">a</p>')).not.toContain("no-restricted-syntax");
  });

  it("keeps no disabled rule that no longer serves", async () => {
    expect(await markup("<script>\n  // eslint-disable-next-line no-debugger -- old\n  let a;\n</script>")).not.toEqual([]);
    expect(await markup("<!-- eslint-disable-next-line svelte/no-at-html-tags -- old -->\n<p>a</p>")).not.toEqual([]);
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
  ])("refuses %s", async (_, declaration, rule) => {
    expect(await sheet(`a { ${declaration}; }`)).toContain(rule);
  });

  it.each([
    "margin: 0 auto",
    "--shift: 0",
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
    "svelte-ignore": /\(\S[^)]*\)/,
  };
  const unexplained = (source: string) =>
    source
      .split("\n")
      .filter((line) => {
        const directive = /(?:\/\/|\/\*|<!--)\s*(eslint-disable|stylelint-disable|svelte-ignore)/.exec(line)?.[1];
        return directive !== undefined && !reason[directive].test(line);
      })
      .map((line) => line.trim());

  it("says why, on its line", () => {
    expect(unexplained(`// ${"eslint-disable"}-next-line no-debugger`)).toHaveLength(1);
    expect(unexplained(`<!-- ${"svelte-ignore"} a11y_autofocus -->`)).toHaveLength(1);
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
