// Linter for the HUD (TypeScript and Svelte 5): catches switch exhaustiveness
// gaps, unsafe HTML injection (`{@html}`), and accidental debugger leaks
// beyond what `svelte-check` enforces (JAR-315), and a control or a drawing
// remade outside the HUD's components (JAR-847).
import eslintPluginSvelte from "eslint-plugin-svelte";
import tseslint from "typescript-eslint";

// What the components alone draw.
const drawn = ["button", "input", "select", "textarea", "dialog", "svg"];

// A value written from the markup is out of Stylelint's reach: `style:`
// directives and computed `style` attributes. A colour, or a number with a
// unit; `0` stays.
const hard = String.raw`/(#[0-9a-fA-F]{3}|(?<![\w-])(rgba?|hsla?|hwb|lab|lch|oklab|oklch|color)\(|(?<![\w.-])-?(?!0+(?![\d.]))(\d*\.)?\d+(px|r?em|ch|ex|pt|pc|cm|mm|in|[sld]?v[whib]|[sld]?vmin|[sld]?vmax|cq[a-z]+|m?s|fr)(?![\w-]))/i`;
const written = ["SvelteStyleDirective", "SvelteAttribute[key.name='style']"];
const hardValues = [
  ...written.flatMap((place) => [
    `${place} SvelteLiteral[value=${hard}]`,
    `${place} Literal[value=${hard}]`,
    `${place} TemplateElement[value.raw=${hard}]`,
  ]),
  // A `style:` value that never changes belongs in the style block: a keyword,
  // a percentage or a bare number as much as a length.
  "SvelteStyleDirective[value.length=1] > SvelteLiteral[value!='0']",
  // The expressions whose own literals are the value, not a test or an argument.
  ...[
    "",
    "> UnaryExpression",
    "> LogicalExpression",
    "> ConditionalExpression",
    "> ConditionalExpression > UnaryExpression",
    "> ConditionalExpression > ConditionalExpression",
  ].map((path) => `SvelteStyleDirective > SvelteMustacheTag ${path} > Literal[raw!=/^(0|null)$/]`),
].map((selector) => ({ selector, message: "A hard value: use a token of design/tokens.css." }));

// `<svelte:element this="button">` is a button too.
const remade = drawn.map((element) => {
  const tag = "SvelteElement[name.name='svelte:element'] > SvelteStartTag";
  return {
    // The parser reads `this="…"` as an attribute, `this={…}` as a directive.
    selector: `${tag} > SvelteAttribute[key.name='this'] > SvelteLiteral[value='${element}'], ${tag} > SvelteSpecialDirective[kind='this'] Literal[value='${element}']`,
    message: `A <${element}> is drawn by lib/ui/ alone.`,
  };
});

export default tseslint.config(
  {
    ignores: ["src/lib/protocol/**"],
  },
  tseslint.configs.base,
  ...eslintPluginSvelte.configs.base,
  {
    linterOptions: { reportUnusedDisableDirectives: "error" },
  },
  {
    files: ["src/**/*.ts", "src/**/*.svelte"],
    languageOptions: {
      parserOptions: {
        parser: tseslint.parser,
        projectService: true,
        extraFileExtensions: [".svelte"],
      },
    },
    rules: {
      "no-debugger": "error",
      "svelte/no-at-html-tags": "error",
      "@typescript-eslint/switch-exhaustiveness-check": [
        "error",
        { considerDefaultExhaustiveForUnions: true },
      ],
    },
  },
  {
    files: ["src/**/*.svelte"],
    rules: {
      "svelte/comment-directive": ["error", { reportUnusedDisableDirectives: true }],
      "svelte/no-unused-svelte-ignore": "error",
      "no-restricted-syntax": ["error", ...hardValues],
    },
  },
  {
    // The components draw these; the demo pages and boards are not shipped.
    files: ["src/**/*.svelte"],
    ignores: ["src/lib/ui/**", "src/lib/demo/**", "src/lib/design/specimen/**"],
    rules: {
      "svelte/no-restricted-html-elements": ["error", ...drawn],
      "no-restricted-syntax": ["error", ...hardValues, ...remade],
    },
  },
);
