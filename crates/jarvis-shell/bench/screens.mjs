// `npm run screens` (JAR-134): starts Vite, captures every entry of
// `screens.list.mjs` in Chromium, with and without `prefers-reduced-motion`,
// sets each beside its mockup and assembles each animation into a GIF, in
// `screens/` (not versioned). Fails when a page does not render, or on any
// console error. `--only a,b` captures those entries alone.
//
// Every image is taken at a fixed instant of the demo clock (`&t=`), never
// in real time, so a run gives the same images each time.

import { mkdir, readFile, rm, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

import { chromium } from "playwright";
import { createServer } from "vite";

import { sideBySide } from "./compose.mjs";
import { encodeGif } from "./gif.mjs";
import { DEFAULT_VIEWPORT, checkList, demoPath, frameTimes } from "./list.mjs";
import list from "./screens.list.mjs";

const shell = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const boards = path.resolve(shell, "../../docs/design/mockups");
const out = path.join(shell, "screens");

/** The two ways each entry is captured. */
const VARIANTS = /** @type {const} */ ([
  { suffix: "", reducedMotion: "no-preference", montage: true },
  { suffix: ".reduced", reducedMotion: "reduce", montage: false },
]);

/**
 * The time zone of every capture: the demo's dates are Paris times (the
 * history's today, `mock::history`), so a capture is the same on any machine.
 */
const TIME_ZONE = "Europe/Paris";

/** How long a page may take to render before the bench gives up on it, in ms. */
const RENDER_TIMEOUT_MS = 15_000;

const { values } = parseArgs({ options: { only: { type: "string" } } });
const entries = select(checkList(list), values.only);

await rm(out, { recursive: true, force: true });
await mkdir(out, { recursive: true });

// Another port than `npm run dev`'s 1420, so the bench runs beside it.
const vite = await createServer({ root: shell, logLevel: "warn", server: { port: 1430, strictPort: false } });
await vite.listen();
const base = vite.resolvedUrls?.local[0];
const browser = await chromium.launch();
/** @type {string[]} */
const errors = [];
/** @type {import("./list.mjs").ManifestEntry[]} */
const manifest = [];
try {
  const workbench = await (await browser.newContext()).newPage();
  for (const entry of entries) {
    const viewport = entry.viewport ?? DEFAULT_VIEWPORT;
    const files = [];
    const urlAt = (/** @type {number} */ t) => new URL(demoPath(entry, t), base).href;
    for (const variant of VARIANTS) {
      const context = await browser.newContext({ viewport, reducedMotion: variant.reducedMotion, timezoneId: TIME_ZONE });
      const page = await context.newPage();
      const seen = watch(page, entry.name + variant.suffix, errors);
      const still = await capture(page, urlAt(entry.t));
      files.push(await save(`${entry.name}${variant.suffix}.png`, still));
      if (variant.montage && entry.mockup !== undefined) {
        const board = await readFile(path.join(boards, entry.mockup.board));
        const montage = await sideBySide(workbench, {
          board,
          crop: entry.mockup,
          hud: still,
          title: entry.title,
          screenWidth: viewport.width,
        });
        files.push(await save(`${entry.name}.side-by-side.png`, montage));
      }
      if (entry.animation !== undefined) {
        const frames = [];
        for (const t of frameTimes(entry.animation)) {
          frames.push(await capture(page, urlAt(t)));
        }
        const { gif, width } = await encodeGif(workbench, frames, entry.animation.fps);
        files.push(await save(`${entry.name}${variant.suffix}.gif`, gif));
        console.log(`${entry.name}${variant.suffix}.gif: ${frames.length} frames, ${width} px, ${(gif.byteLength / 1e6).toFixed(2)} MB`);
      }
      seen.stop();
      await context.close();
    }
    manifest.push({ name: entry.name, files, tickets: entry.tickets ?? [] });
  }
  await writeFile(path.join(out, "manifest.json"), `${JSON.stringify(manifest, null, 2)}\n`);
} finally {
  await browser.close();
  await vite.close();
}

if (errors.length > 0) {
  console.error(`\n${errors.length} error(s):\n${errors.join("\n")}`);
  process.exit(1);
}
console.log(`\n${manifest.reduce((n, e) => n + e.files.length, 0)} files in ${path.relative(process.cwd(), out) || "."}`);

/**
 * Opens a demo address, waits for it to render, for every part marked
 * `aria-busy="true"` to finish loading, and for its fonts, then captures the
 * window. CSS animations are stopped by Playwright: what moves must read
 * the demo clock, or it shows in no GIF.
 *
 * @param {import("playwright").Page} page
 * @param {string} url
 * @returns {Promise<Buffer>}
 * @throws When the page shows an error or nothing.
 */
async function capture(page, url) {
  await page.goto(url);
  // `App.svelte` marks the document once the demo has rendered, or failed;
  // a part that loads after that says so with `aria-busy`, as it should for
  // a screen reader.
  await page.waitForFunction(
    () => document.documentElement.dataset.demo !== undefined && document.querySelector('[aria-busy="true"]') === null,
    null,
    { timeout: RENDER_TIMEOUT_MS },
  );
  const alert = await page.locator("main > [role=alert]").textContent({ timeout: 1 }).catch(() => null);
  if (alert !== null) throw new Error(`${url} did not render: ${alert}`);
  await page.evaluate(async () => {
    await document.fonts.ready;
    await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
  });
  return page.screenshot({ animations: "disabled", caret: "hide" });
}

/**
 * Records the page's console errors and uncaught exceptions under `label`.
 *
 * @param {import("playwright").Page} page
 * @param {string} label
 * @param {string[]} errors
 */
function watch(page, label, errors) {
  /** @param {import("playwright").ConsoleMessage} message */
  const onConsole = (message) => {
    if (message.type() === "error") errors.push(`${label}: console: ${message.text()}`);
  };
  /** @param {Error} error */
  const onError = (error) => errors.push(`${label}: ${error.message}`);
  page.on("console", onConsole);
  page.on("pageerror", onError);
  return {
    stop() {
      page.off("console", onConsole);
      page.off("pageerror", onError);
    },
  };
}

/**
 * @param {string} name
 * @param {Uint8Array} bytes
 */
async function save(name, bytes) {
  await writeFile(path.join(out, name), bytes);
  return name;
}

/**
 * @param {import("./list.mjs").Entry[]} entries
 * @param {string | undefined} only
 */
function select(entries, only) {
  if (only === undefined) return entries;
  const names = only.split(",");
  const unknown = names.filter((name) => !entries.some((entry) => entry.name === name));
  if (unknown.length > 0) throw new Error(`no screen named ${unknown.join(", ")}`);
  return entries.filter((entry) => names.includes(entry.name));
}
