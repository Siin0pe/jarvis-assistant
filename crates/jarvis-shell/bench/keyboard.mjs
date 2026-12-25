// `npm run keyboard`: plays `keyboard.list.mjs` in Chromium with real key
// presses, on the demo pages of `npm run dev` at fixed instants. Each entry is
// walked with Tab then Shift+Tab, then its flows are played. Prints what it
// found and writes `screens/keyboard.json` (not versioned). It reports, it does
// not gate: a finding is checked by hand before it is a defect
// (`docs/research/keyboard-and-silent-use.md`). `--only a,b` plays those alone.

import { mkdir, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

import { chromium } from "playwright";
import { createServer } from "vite";

import { checkWalks, verdict } from "./keyboard.rules.mjs";
import list from "./keyboard.list.mjs";
import { DEFAULT_VIEWPORT, demoPath } from "./list.mjs";

const shell = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const RENDER_TIMEOUT_MS = 15_000;
/** Presses a `tab` step may take to reach its control. */
const MAX_TABS = 120;
const NATIVE = 'a[href], area[href], button, input:not([type="hidden"]), select, textarea, summary';
const FOCUSABLE = `${NATIVE}, iframe, [tabindex]:not([tabindex="-1"]), [contenteditable]:not([contenteditable="false"])`;
/** Fields that `Tab` crosses a segment at a time, keeping the focus. */
const SEGMENTED = /^input\[(date|datetime-local|month|time|week)\]/;
/** Widgets whose items the arrows reach, so `tabindex="-1"` on them is right. */
const ROVING = "[role=menu], [role=tablist], [role=radiogroup], [role=listbox]";
const ROVING_ITEM = "[role=menuitem], [role=tab], [role=radio], [role=option]";

const { values } = parseArgs({ options: { only: { type: "string" } } });
const only = values.only?.split(",");
const entries = checkWalks(list).filter((entry) => only === undefined || only.includes(entry.name));
const unknown = only?.filter((name) => !entries.some((entry) => entry.name === name)) ?? [];
if (unknown.length > 0) throw new Error(`no screen named ${unknown.join(", ")}`);

const vite = await createServer({ root: shell, logLevel: "warn", server: { port: 1440, strictPort: false } });
await vite.listen();
const base = vite.resolvedUrls?.local[0];
const browser = await chromium.launch();
/** @type {import("./keyboard.rules.mjs").Report[]} */
const reports = [];
try {
  for (const entry of entries) {
    const report = empty(entry.name);
    await play(entry, report).catch((error) => report.errors.push(error.message.split("\n")[0]));
    reports.push(report);
    const { ok, lines } = verdict(report);
    console.log(`${ok ? "ok  " : "SEEN"} ${entry.name} (${report.stops.length} stops)`);
    for (const line of lines) console.log(`       ${line}`);
  }
} finally {
  await browser.close();
  await vite.close();
}
await mkdir(path.join(shell, "screens"), { recursive: true });
await writeFile(path.join(shell, "screens", "keyboard.json"), `${JSON.stringify(reports, null, 2)}\n`);

/** @param {import("./keyboard.rules.mjs").Walk} entry */
async function play(entry, report) {
  if (entry.walk !== false) {
    report.walked = true;
    await withPage(entry, report, async (page) => {
      for (const step of entry.before ?? []) await run(page, step);
      await walk(page, report);
    });
  }
  for (const flow of entry.flows ?? []) {
    await withPage(entry, report, async (page) => {
      const steps = [...(entry.before ?? []), ...flow.steps];
      let done = 0;
      try {
        for (const step of steps) {
          await run(page, step);
          done += 1;
        }
        report.flows.push({ name: flow.name, failed: null });
      } catch (error) {
        const now = await focused(page);
        report.flows.push({ name: flow.name, failed: `${JSON.stringify(steps[done])}: ${error.message.split("\n")[0]} (focus: ${now?.name ?? "body"})` });
      }
    });
  }
}

/** @returns {import("./keyboard.rules.mjs").Report} */
function empty(name) {
  return { name, walked: false, stops: [], missed: [], missedBack: [], mouseOnly: [], flows: [], trapped: [], errors: [] };
}

async function withPage(entry, report, play) {
  const context = await browser.newContext({ viewport: entry.viewport ?? DEFAULT_VIEWPORT, reducedMotion: "reduce", timezoneId: "Europe/Paris" });
  try {
    await context.addInitScript(() => {
      globalThis.__sent = [];
      addEventListener("jarvis:demo-command", (event) => globalThis.__sent.push(event.detail));
    });
    const page = await context.newPage();
    page.on("pageerror", (error) => report.errors.push(error.message));
    await page.goto(new URL(demoPath(entry, entry.t), base).href);
    await page.waitForFunction(
      () => document.documentElement.dataset.demo !== undefined && document.querySelector('[aria-busy="true"]') === null,
      null,
      { timeout: RENDER_TIMEOUT_MS },
    );
    await page.evaluate(() => document.fonts.ready);
    await settle(page);
    await play(page);
  } finally {
    await context.close();
  }
}

/** Two frames, then a moment for what a key press started. */
async function settle(page) {
  await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));
  await page.waitForTimeout(80);
}

/** One step of a flow; throws when it does not hold. */
async function run(page, step) {
  if ("tab" in step) {
    for (let i = 0; i < MAX_TABS; i++) {
      if (matches(await focused(page), step.tab)) return;
      await page.keyboard.press("Tab");
      await settle(page);
    }
    throw new Error("not reached with Tab");
  }
  if ("press" in step) {
    await page.keyboard.press(step.press);
    return settle(page);
  }
  if ("type" in step) {
    await page.keyboard.type(step.type);
    return settle(page);
  }
  if ("sent" in step) {
    const sent = await page.evaluate(() => globalThis.__sent);
    const same = (command) => Object.entries(step.sent).every(([key, value]) => command[key] === value);
    if (!sent.some(same)) throw new Error(`sent ${JSON.stringify(sent)}`);
    return;
  }
  if ("focus" in step) {
    if (!matches(await focused(page), step.focus)) throw new Error("focus is elsewhere");
    return;
  }
  if ("kept" in step) {
    if ((await focused(page)) === null) throw new Error("focus is lost on <body>");
    return;
  }
  if ("shown" in step) return page.locator(step.shown).first().waitFor({ state: "visible", timeout: 2000 });
  if ("gone" in step) return page.locator(step.gone).first().waitFor({ state: "hidden", timeout: 2000 });
  throw new Error("unknown step");
}

function matches(stop, name) {
  return stop !== null && stop.name.toLowerCase().includes(name.toLowerCase());
}

/** The deepest focused element, through the plugins' frames; `null` on `<body>`. */
async function focused(page) {
  let frame = page.mainFrame();
  for (;;) {
    const handle = await frame.evaluateHandle(() => document.activeElement);
    const element = handle.asElement();
    if (element === null) return null;
    const inner = await element.contentFrame();
    if (inner !== null) {
      const has = await inner.evaluate(() => document.activeElement !== null && document.activeElement !== document.body);
      if (has) {
        frame = inner;
        continue;
      }
    }
    const info = await element.evaluate(describe);
    return info === null ? null : { ...info, element, frame };
  }
}

/** Runs in the page. */
function describe(element) {
  if (element === document.body || element === document.documentElement) return null;
  const label =
    element.getAttribute("aria-label") ||
    element.getAttribute("aria-labelledby")?.split(" ").map((id) => document.getElementById(id)?.textContent).join(" ") ||
    element.labels?.[0]?.textContent ||
    (element.tagName === "SELECT" ? element.id : element.innerText) ||
    element.getAttribute("placeholder") ||
    element.getAttribute("title") ||
    "";
  element.dataset.kb ??= `${Math.random().toString(36).slice(2)}`;
  const box = element.getBoundingClientRect();
  const hit = document.elementFromPoint(box.x + box.width / 2, box.y + box.height / 2);
  return {
    id: element.dataset.kb,
    name: `${element.tagName.toLowerCase()}${element.type && element.tagName === "INPUT" ? `[${element.type}]` : ""} « ${label.replace(/\s+/g, " ").trim().slice(0, 60)} »`,
    inView: box.width > 0 && box.right > 0 && box.bottom > 0 && box.left < innerWidth && box.top < innerHeight,
    covered: hit !== null && !element.contains(hit) && ![...(element.labels ?? [])].some((l) => l.contains(hit)) ? `${hit.tagName.toLowerCase()}.${hit.className}` : null,
  };
}

/** Every control a mouse could use, by frame, and what only a mouse can use. */
async function controls(page) {
  const found = [];
  const mouse = [];
  const closed = [];
  for (const frame of page.frames()) {
    const part = await frame.evaluate(({ selector, native, roving, item }) => {
      const visible = (element) => {
        const style = getComputedStyle(element);
        const box = element.getBoundingClientRect();
        // `checkVisibility` also refuses what a folded `<details>` holds.
        return element.checkVisibility() && box.width > 1 && box.height > 1 && style.visibility !== "hidden" && element.closest("[inert]") === null;
      };
      const modal = document.querySelector("dialog:modal");
      const scope = modal ?? document.body;
      const arrows = (element) => element.getAttribute("tabindex") === "-1" && element.closest(roving) !== null;
      const list = [...scope.querySelectorAll(`${selector}, ${native}`)]
        .filter((element) => visible(element) && !element.matches(":disabled") && !arrows(element))
        .map((element) => {
          element.dataset.kb ??= `${Math.random().toString(36).slice(2)}`;
          const label = element.getAttribute("aria-label") || element.labels?.[0]?.textContent || element.innerText || element.tagName;
          return {
            id: element.dataset.kb,
            group: element.type === "radio" ? `radio:${element.name}` : null,
            frame: element.tagName === "IFRAME",
            name: `${element.tagName.toLowerCase()} « ${label.replace(/\s+/g, " ").trim().slice(0, 60)} »`,
          };
        });
      const pointer = [...scope.querySelectorAll("*")]
        .filter(
          (element) =>
            visible(element) &&
            ["pointer", "grab"].includes(getComputedStyle(element).cursor) &&
            !["pointer", "grab"].includes(getComputedStyle(element.parentElement).cursor) &&
            element.closest(`${selector}, ${native}, ${item}, label`) === null &&
            element.querySelector(`${selector}, ${native}`) === null,
        )
        .map((element) => `${element.tagName.toLowerCase()}.${element.getAttribute("class")} « ${element.textContent.replace(/\s+/g, " ").trim().slice(0, 40)} »`);
      // The arrows move inside these groups only once Tab has entered them.
      const closed = [...scope.querySelectorAll("[role=tablist], [role=radiogroup]")]
        .filter((group) => {
          const items = [...group.querySelectorAll(item)].filter(visible);
          return items.length > 0 && items.every((one) => one.getAttribute("tabindex") === "-1");
        })
        .map((group) => group.getAttribute("aria-label") ?? group.getAttribute("role"));
      return { list, pointer, closed };
    }, { selector: FOCUSABLE, native: NATIVE, roving: ROVING, item: ROVING_ITEM });
    found.push(...part.list);
    mouse.push(...part.pointer);
    closed.push(...part.closed);
  }
  return { found, mouse, closed };
}

/** Whether focusing the element changes what is drawn around it. */
async function marked(page, stop) {
  // A radio's or a checkbox's ring may be drawn on the card or row around it.
  const around = (await stop.element.evaluateHandle((element) => element.closest("label") ?? element)).asElement();
  const box = await around?.boundingBox();
  if (!box) return false;
  const view = page.viewportSize();
  const x = Math.max(0, box.x - 8);
  const y = Math.max(0, box.y - 8);
  const clip = { x, y, width: Math.min(view.width - x, box.width + 16), height: Math.min(view.height - y, box.height + 16) };
  if (clip.width <= 0 || clip.height <= 0) return false;
  const shoot = () => page.screenshot({ clip, animations: "disabled", caret: "hide" });
  const on = await shoot();
  // `blur()` leaves the focus on a date field's picker button, inside it:
  // the focus goes to an element added beside it, removed at once.
  await stop.element.evaluate((element) => {
    // A closed `<details>` draws only its summary: an element added in it
    // would take no focus.
    const host = element.tagName === "SUMMARY" ? element.parentElement.parentElement : element.parentElement;
    const away = host.appendChild(document.createElement("span"));
    away.tabIndex = -1;
    away.style.position = "fixed";
    away.focus({ preventScroll: true });
    away.remove();
  });
  const off = await shoot();
  await stop.element.evaluate((element) => element.focus({ preventScroll: true }));
  return !on.equals(off);
}

async function walk(page, report) {
  const { found, mouse, closed } = await controls(page);
  report.mouseOnly = mouse;
  const presses = found.length * 2 + 10;
  for (const [key, into] of [["Tab", "missed"], ["Shift+Tab", "missedBack"]]) {
    const seen = new Set();
    const checked = new Set();
    let previous = null;
    for (let i = 0; i < presses; i++) {
      await page.keyboard.press(key);
      await settle(page);
      const stop = await focused(page);
      // The same control twice in a row: the key no longer moves the focus.
      if (stop !== null && stop.id === previous && seen.size > 1 && !SEGMENTED.test(stop.name) && !report.trapped.includes(`${key} on ${stop.name}`)) {
        report.trapped.push(`${key} on ${stop.name}`);
      }
      previous = stop?.id ?? null;
      if (stop === null) continue;
      seen.add(stop.id);
      // A frame holding the focus is reached through its content.
      const host = await stop.frame.frameElement().catch(() => null);
      if (host !== null) seen.add(await host.evaluate((element) => element.dataset.kb));
      // Checked in both directions: scrolling backwards can hide a row. A stop
      // is listed again only when the second direction shows it otherwise.
      if (!checked.has(stop.id)) {
        checked.add(stop.id);
        const shown = { id: stop.id, name: stop.name, inView: stop.inView, covered: stop.covered, marked: await marked(page, stop) };
        const same = (s) => s.id === shown.id && s.inView === shown.inView && s.covered === shown.covered && s.marked === shown.marked;
        if (!report.stops.some(same)) report.stops.push(shown);
      }
    }
    const groups = new Set(found.filter((c) => c.group !== null && seen.has(c.id)).map((c) => c.group));
    report[into] = found.filter((c) => !seen.has(c.id) && !(c.group !== null && groups.has(c.group))).map((c) => c.name);
  }
  report.missed.push(...closed.map((name) => `the group « ${name} », no item of which is a Tab stop`));
}
