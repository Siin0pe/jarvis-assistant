// Linter for the HUD (TypeScript and Svelte 5): catches switch exhaustiveness
// gaps, unsafe HTML injection (`{@html}`), and accidental debugger leaks
// beyond what `svelte-check` enforces (JAR-315).
import eslintPluginSvelte from "eslint-plugin-svelte";
import tseslint from "typescript-eslint";

export default tseslint.config(
  {
    ignores: ["src/lib/protocol/**"],
  },
  tseslint.configs.base,
  ...eslintPluginSvelte.configs.base,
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
);
