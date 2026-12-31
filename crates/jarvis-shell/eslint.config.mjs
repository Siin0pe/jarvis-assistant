// Linter for the HUD (TypeScript and Svelte 5): catches switch exhaustiveness
// gaps, unsafe HTML injection (`{@html}`), and accidental debugger leaks
// beyond what `svelte-check` enforces (JAR-315), and a control or a drawing
// remade outside the HUD's components (JAR-847).
import eslintPluginSvelte from "eslint-plugin-svelte";
import tseslint from "typescript-eslint";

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
      // A value written in a `style:` directive is out of Stylelint's reach.
      "no-restricted-syntax": [
        "error",
        {
          selector: "SvelteStyleDirective > SvelteLiteral[value=/(#[0-9a-fA-F]{3}|[0-9](px|em|rem|ms|s|vw|vh)\\b)/]",
          message: "A hard value: use a token of design/tokens.css.",
        },
      ],
    },
  },
  {
    // The components draw these; the demo pages and boards are not shipped.
    files: ["src/**/*.svelte"],
    ignores: ["src/lib/ui/**", "src/lib/demo/**", "src/lib/design/specimen/**"],
    rules: {
      "svelte/no-restricted-html-elements": ["error", "button", "input", "select", "textarea", "dialog", "svg"],
    },
  },
);
