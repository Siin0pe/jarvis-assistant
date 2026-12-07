// Front tests (JAR-133): the store and the demo replay, run by `npm test`.
// Apart from `vite.config.ts`, so `npm run dev` and `npm run build` never
// load vitest.
import { defineConfig, mergeConfig } from "vitest/config";
import viteConfig from "./vite.config";

export default defineConfig((env) =>
  mergeConfig(viteConfig(env), {
    test: {
      include: ["src/**/*.test.ts"],
      environment: "node",
    },
  }),
);
