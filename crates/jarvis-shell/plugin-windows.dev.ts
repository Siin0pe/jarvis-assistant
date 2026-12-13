// `npm run dev` and the capture bench only: serves the plugins' window pages
// at `/jarvis-plugin/<plugin id>/<file>` as the shell serves them under its
// `jarvis-plugin` scheme (`src-tauri/src/plugin_windows.rs`): the folder of
// the manifest's `[front.window] page`, nothing above it, with the page's
// CSP and the header its frame's module scripts need.
import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, resolve, sep } from "node:path";
import type { Plugin } from "vite";

const PLUGINS = resolve(import.meta.dirname, "../../plugins");
const CSP =
  "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; " +
  "font-src 'self'; connect-src 'none'; frame-src 'none'; form-action 'none'; base-uri 'none'";
const TYPES: Record<string, string> = {
  html: "text/html; charset=utf-8",
  js: "text/javascript; charset=utf-8",
  css: "text/css; charset=utf-8",
};

/** Each plugin id with a window, and its page's folder. */
function windowFolders(): Map<string, string> {
  const folders = new Map<string, string>();
  for (const folder of readdirSync(PLUGINS)) {
    let manifest: string;
    try {
      manifest = readFileSync(join(PLUGINS, folder, "jarvis-plugin.toml"), "utf8");
    } catch {
      continue;
    }
    const id = /^id = "([^"]+)"/m.exec(manifest)?.[1];
    const page = /^page = "([^"]+)\/[^"/]+"/m.exec(manifest)?.[1];
    if (id !== undefined && page !== undefined) folders.set(id, resolve(PLUGINS, folder, page));
  }
  return folders;
}

export function pluginWindows(): Plugin {
  return {
    name: "jarvis-plugin-windows",
    apply: "serve",
    configureServer(server) {
      server.middlewares.use("/jarvis-plugin/", (request, response) => {
        const [id, ...rest] = decodeURIComponent((request.url ?? "").split("?")[0]).replace(/^\//, "").split("/");
        const folder = windowFolders().get(id);
        const file = folder === undefined ? null : resolve(folder, ...rest);
        response.setHeader("Content-Security-Policy", CSP);
        response.setHeader("Access-Control-Allow-Origin", "*");
        if (file === null || !file.startsWith(folder + sep) || !statSync(file, { throwIfNoEntry: false })?.isFile()) {
          response.statusCode = 404;
          response.end();
          return;
        }
        response.setHeader("Content-Type", TYPES[file.slice(file.lastIndexOf(".") + 1)] ?? "application/octet-stream");
        response.end(readFileSync(file));
      });
    },
  };
}
