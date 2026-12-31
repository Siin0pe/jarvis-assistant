// Browser side of the comparison bench: opens the mockup and a HUD demo at
// one size and theme, runs a mockup state's actions, captures both pages and
// measures the CSS properties the pairs ask for. The Vite server, browser and
// output folder are owned by `compare.mjs`.

import path from "node:path";
import { pathToFileURL } from "node:url";

import { themedDemo } from "./compare-rules.mjs";
import { demoPath } from "./list.mjs";
import { MOCKUP_TIME } from "./compare-mockup.mjs";

const TIME_ZONE = "Europe/Paris";
const LOCALE = "fr-FR";
const RENDER_TIMEOUT_MS = 15_000;
// A paused clock can only be set ahead of the installed one.
const CLOCK_LEAD_MS = 60_000;

// CSS animations and transitions are frozen so a capture and its measures
// are the same on every run and match what Playwright's screenshot shows.
const FREEZE_STYLE = "*,*::before,*::after{animation:none!important;transition:none!important}";

/**
 * Opens the mockup at one viewport and theme, runs `script`, freezes CSS
 * motion and hides the Simuler panel. Call `close` when done.
 *
 * @param {import("playwright").Browser} browser
 * @param {{ mockupDir: string, script: string[], width: number, height: number, theme: string }} input
 */
export async function openMockupPage(browser, { mockupDir, script, width, height, theme }) {
  const context = await browser.newContext({ viewport: { width, height }, timezoneId: TIME_ZONE, locale: LOCALE });
  await context.route(/^https?:\/\//, (route) => route.abort());
  const page = await context.newPage();
  const errors = watch(page);
  await page.addInitScript((tone) => {
    localStorage.setItem("jv-sim", "1");
    localStorage.setItem("jv-theme", tone);
    let seed = 1;
    Math.random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  }, theme === "light" ? "Clair" : "Sombre");
  // Paused: the mockup only moves by `runFor`, never with the machine's load.
  await page.clock.install({ time: MOCKUP_TIME.getTime() - CLOCK_LEAD_MS });
  await page.clock.pauseAt(MOCKUP_TIME);
  await page.goto(pathToFileURL(path.join(mockupDir, "index.html")).href);
  await page.clock.runFor(300);
  await page.addStyleTag({ content: `.sim{visibility:hidden!important}${FREEZE_STYLE}` });
  try {
    for (const action of script) {
      await runMockupAction(page, action);
      await page.clock.runFor(50);
    }
    await page.clock.runFor(100);
    await page.evaluate(async (tone) => {
      document.documentElement.dataset.jarvis = tone;
      await document.fonts.ready;
    }, theme === "light" ? "light" : "dark");
  } catch (error) {
    await context.close();
    throw error;
  }
  return {
    page,
    errors,
    close: () => context.close(),
  };
}

/**
 * @param {import("playwright").Page} page
 * @param {string | number} action
 */
async function runMockupAction(page, action) {
  if (typeof action === "number") {
    await page.clock.runFor(action);
    return;
  }
  if (action.startsWith("@")) {
    const [name, ...rest] = action.slice(1).split("|");
    const arg = rest.join("|");
    await page.evaluate(
      ([act, wanted]) => {
        const found = [...document.querySelectorAll(`#app [data-act="${CSS.escape(act)}"]`)].filter(
          (element) => wanted === "" || element.dataset.arg === wanted,
        );
        if (found.length === 0) throw new Error(`no mockup control ${act}${wanted === "" ? "" : ` ${wanted}`}`);
        found[0].click();
      },
      [name, arg],
    );
    return;
  }
  if (action.startsWith("!")) {
    await page.keyboard.press(action.slice(1));
    return;
  }
  if (action.startsWith("#")) {
    await page.fill("#say", action.slice(action.indexOf(":") + 1));
    return;
  }
  if (action === "%") {
    await page.setInputFiles("#file", [
      { name: "devis.pdf", mimeType: "application/pdf", buffer: Buffer.from("x") },
      { name: "notes.txt", mimeType: "text/plain", buffer: Buffer.from("x") },
    ]);
    return;
  }
  if (action.startsWith("~")) {
    await page.click(action.slice(1), { button: "right" });
    return;
  }
  await page.evaluate((value) => {
    if (!document.querySelector(".simbox")) document.querySelector(".simbtn").click();
    const button = document.querySelector(`[data-act="sim"][data-arg="${CSS.escape(value)}"]`);
    if (button === null) throw new Error(`no mockup simulation ${value}`);
    button.click();
  }, action);
}

/**
 * Opens one HUD demo page at one viewport and theme. Call `close` when done.
 *
 * @param {import("playwright").Browser} browser
 * @param {{ base: string, demo: { demo: string, query?: Record<string, string>, t: number, flags?: string[], click?: string }, width: number, height: number, theme: string }} input
 */
export async function openHudPage(browser, { base, demo, width, height, theme }) {
  const origin = new URL(base).origin;
  const context = await browser.newContext({ viewport: { width, height }, timezoneId: TIME_ZONE, locale: LOCALE });
  await context.route(/^https?:\/\//, (route) =>
    route.request().url().startsWith(origin) ? route.continue() : route.abort(),
  );
  const page = await context.newPage();
  const errors = watch(page);
  const tone = theme === "light" ? "light" : "dark";
  // Canvases read the theme as they are built, and some demos write it back to
  // dark: every write of it keeps the wanted one.
  await page.addInitScript(holdTheme, tone);
  // A demo without its own clock shows the mockup's date, not today's. Timers
  // keep running.
  await page.clock.setFixedTime(MOCKUP_TIME);
  const url = new URL(demoPath(themedDemo(demo, theme), demo.t), base).href;
  try {
    // Idle, so a section that loads its data through a late module is loaded.
    await page.goto(url, { waitUntil: "networkidle", timeout: 120_000 });
    await page.waitForFunction(
      // Some demos load their fixture after `data-demo`: wait for the screen too.
      () =>
        document.documentElement.dataset.demo !== undefined &&
        document.querySelector("main > *") !== null &&
        document.querySelector('[aria-busy="true"]') === null,
      null,
      { timeout: RENDER_TIMEOUT_MS },
    );
    const alert = await page.locator("main > [role=alert]").textContent({ timeout: 1 }).catch(() => null);
    if (alert !== null) throw new Error(`HUD demo did not render: ${alert}`);
    // A window the demo opens only on a click.
    if (demo.click !== undefined) await page.click(demo.click, { timeout: RENDER_TIMEOUT_MS });
    // The plugin page of a function window is a frame of its own, and marks
    // itself busy while it loads its data.
    for (const frame of page.frames()) {
      await frame.waitForFunction(() => document.querySelector('[aria-busy="true"]') === null, null, {
        timeout: RENDER_TIMEOUT_MS,
      });
      await frame.addStyleTag({ content: FREEZE_STYLE });
      await frame.evaluate(async () => {
        await document.fonts.ready;
      });
    }
    await page.evaluate(async () => {
      await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
    });
    await page.evaluate((tone) => {
      document.documentElement.dataset.theme = tone;
    }, tone);
  } catch (error) {
    await context.close();
    throw error;
  }
  return {
    page,
    errors,
    close: () => context.close(),
  };
}

/**
 * Runs in each page before its scripts and pins the top document's theme.
 *
 * @param {string} wanted
 */
function holdTheme(wanted) {
  if (window !== window.top) return;
  const pin = () => {
    const root = document.documentElement;
    const data = root.dataset;
    data.theme = wanted;
    Object.defineProperty(root, "dataset", {
      value: new Proxy(data, {
        set: (target, key, value) => {
          target[key] = key === "theme" ? wanted : value;
          return true;
        },
      }),
    });
  };
  if (document.documentElement !== null) return pin();
  new MutationObserver((_, observer) => {
    if (document.documentElement === null) return;
    observer.disconnect();
    pin();
  }).observe(document, { childList: true });
}

/**
 * @param {import("playwright").Page} page
 */
function watch(page) {
  /** @type {string[]} */
  const errors = [];
  page.on("console", (message) => {
    if (message.type() === "error") errors.push(`console: ${message.text()}`);
  });
  page.on("pageerror", (error) => errors.push(`page error: ${error.message}`));
  return errors;
}

/**
 * @param {import("playwright").Page} page
 */
export async function screenshot(page) {
  return page.screenshot({ animations: "disabled", caret: "hide" });
}

/**
 * Measures every target in `targets` on `page`. Targets in the plugin frame
 * are measured in the frame of the HUD's function window.
 *
 * @param {import("playwright").Page} page
 * @param {Record<string, { selector: string, pseudo?: string, frame?: string }>} targets
 * @param {string[]} properties
 * @returns {Promise<Record<string, Record<string, any> | null>>}
 */
export async function measurePage(page, targets, properties) {
  const main = {};
  const plugin = {};
  for (const [key, target] of Object.entries(targets)) {
    if (target.frame === "plugin") plugin[key] = target;
    else main[key] = target;
  }
  /** @type {Record<string, Record<string, any> | null>} */
  const measured = {};
  if (Object.keys(main).length > 0) {
    Object.assign(measured, await page.evaluate(measureInDocument, { targets: main, properties }));
  }
  if (Object.keys(plugin).length > 0) {
    const frame = page.frames().find((one) => one !== page.mainFrame() && /\/jarvis-plugin\//.test(one.url()));
    if (frame === undefined) {
      for (const key of Object.keys(plugin)) measured[key] = null;
    } else {
      Object.assign(measured, await frame.evaluate(measureInDocument, { targets: plugin, properties }));
    }
  }
  return measured;
}

/**
 * Runs in the page and returns each existing target's measured properties.
 * A hidden or absent element is `null`.
 *
 * @param {{ targets: Record<string, { selector: string, pseudo?: string }>, properties: string[] }} input
 */
function measureInDocument({ targets, properties }) {
  const geometry = new Set(["left", "top", "right", "bottom", "width", "height"]);
  const widths = new Set(["border-top-width", "border-right-width", "border-bottom-width", "border-left-width"]);

  /** @param {Element} element */
  function displayedScale(element) {
    let scale = 1;
    let node = element;
    while (node !== null) {
      const transform = getComputedStyle(node).transform;
      if (transform !== "" && transform !== "none") {
        const matrix = new DOMMatrixReadOnly(transform);
        const sx = Math.hypot(matrix.a, matrix.b);
        const sy = Math.hypot(matrix.c, matrix.d);
        scale *= (sx + sy) / 2;
      }
      node = node.parentElement;
    }
    return scale;
  }

  /** @type {Record<string, any>} */
  const result = {};
  for (const [key, target] of Object.entries(targets)) {
    let element;
    try {
      element = document.querySelector(target.selector);
    } catch {
      result[key] = null;
      continue;
    }
    if (!(element instanceof Element)) {
      result[key] = null;
      continue;
    }
    const rect = element.getBoundingClientRect();
    const own = getComputedStyle(element);
    if ((rect.width <= 0 && rect.height <= 0) || own.display === "none" || own.visibility === "hidden") {
      result[key] = null;
      continue;
    }
    const style = target.pseudo === undefined ? own : getComputedStyle(element, target.pseudo);
    const values = {};
    for (const property of properties) {
      if (geometry.has(property)) values[property] = rect[property];
      else if (property === "text") values[property] = (element.textContent ?? "").replace(/\s+/g, " ").trim();
      else if (property === "font-size") values[property] = parseFloat(style.fontSize) * displayedScale(element);
      else if (widths.has(property)) values[property] = parseFloat(style.getPropertyValue(property));
      else values[property] = style.getPropertyValue(property);
    }
    result[key] = values;
  }
  return result;
}
