// Front tests: the store, the demo replay and the
// components, run by `npm test`. Apart from `vite.config.ts`, so `npm run
// dev` and `npm run build` never load vitest. Components mount in happy-dom
// (a test file asks for it with `// @vitest-environment happy-dom`), with
// Svelte's browser build: its default export for Node renders on a server.
import { defineConfig, mergeConfig } from "vitest/config";
import viteConfig from "./vite.config";

// The demo's dates are Paris times (the history's today, `mock::history`):
// the tests read them on that calendar on any machine. Set before the
// workers start, which inherit it.
process.env.TZ = "Europe/Paris";

export default defineConfig((env) =>
  mergeConfig(viteConfig(env), {
    resolve: { conditions: ["browser"] },
    test: {
      include: ["src/**/*.test.ts"],
      environment: "node",
      // Node 25 and later define an empty `localStorage` of their own, which hides happy-dom's.
      execArgv: ["--no-experimental-webstorage"],
      // Vitest empties every stylesheet a test imports; the sheet the HUD
      // sends a plugin's page and the tokens are text the tests read.
      css: { include: [/function-window\/kit\.css/, /design\/tokens\.css/] },
    },
  }),
);
