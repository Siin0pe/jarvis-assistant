// `npm run compare`: captures the validated mockup and the HUD in the same
// state, size and theme, sets them side by side and reports every measured
// property against its tolerance. Exits non-zero on any gap, missing demo
// or unreadable page. `--mockup` names the folder holding the mockup's
// `index.html`; `--list` prints the zones and their states.

import { mkdir, readFile, rm, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

import { chromium } from "playwright";
import { createServer, loadConfigFromFile } from "vite";

import { sideBySideCaptures } from "./compose.mjs";
import { ZONES } from "./compare-zones.mjs";
import { MOCKUP_STATES } from "./compare-mockup.mjs";
import { measurePage, openHudPage, openMockupPage, screenshot } from "./compare-capture.mjs";
import {
  PROPERTIES,
  compareValue,
  formatErrorLine,
  formatImageLine,
  formatMissingLine,
  formatNoDemoLine,
  formatPropertyLine,
  formatSummary,
  isMockupPage,
  mockupFolder,
  parseSizes,
  parseThemes,
  selectStates,
  targetKey,
  targetOf,
} from "./compare-rules.mjs";

const shell = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const out = path.join(shell, "compare");
const PROPERTY_NAMES = Object.keys(PROPERTIES);
const GEOMETRY = new Set(["left", "top", "right", "bottom", "width", "height"]);

const USAGE = `Usage: npm run compare -w jarvis-shell -- --mockup <folder> [options]

Options:
  --mockup <folder>   folder holding the validated mockup's index.html (or HUD_MOCKUP)
  --only <selector>   a zone, zone/state, or a comma-separated list of both
  --size <sizes>      commas of 1440x900, 1920x1080, 1280x800, 960x600
  --theme <themes>    dark, light, or both (dark,light by default)
  --list              print the zones and their states, then exit
  --help              print this help`;

try {
  await main();
} catch (error) {
  console.error(`compare: ${error instanceof Error ? error.message : String(error)}`);
  process.exitCode = 2;
}

async function main() {
  let values;
  try {
    ({ values } = parseArgs({
      options: {
        mockup: { type: "string" },
        only: { type: "string" },
        size: { type: "string" },
        theme: { type: "string" },
        list: { type: "boolean" },
        help: { type: "boolean" },
      },
      strict: true,
      allowPositionals: false,
    }));
  } catch (error) {
    throw new Error(`${error instanceof Error ? error.message : String(error)}\n${USAGE}`);
  }
  if (values.help) {
    console.log(USAGE);
    return;
  }
  if (values.list) {
    for (const zone of ZONES) {
      console.log(zone.name);
      for (const state of zone.states) {
        console.log(`  ${state.name}${state.demo === null ? " (sans démo)" : ""}`);
      }
    }
    return;
  }
  const folder = values.mockup ?? process.env.HUD_MOCKUP;
  if (folder === undefined || folder.trim() === "") {
    throw new Error(
      `missing --mockup; pass the folder that contains the validated mockup's index.html ` +
        `(for example: npm run compare -w jarvis-shell -- --mockup <folder> --only <zone>)\n${USAGE}`,
    );
  }
  const mockupDir = mockupFolder(folder, process.env.INIT_CWD ?? process.cwd());
  const html = await readFile(path.join(mockupDir, "index.html"), "utf8").catch(() => null);
  if (html === null || !isMockupPage(html)) {
    throw new Error(
      `${mockupDir} has no index.html of the mockup; pass --mockup with the folder of the validated mockup, ` +
        `the one that holds index.html and src/`,
    );
  }

  const selected = selectStates(ZONES, values.only);
  const sizes = parseSizes(values.size);
  const themes = parseThemes(values.theme);

  await rm(out, { recursive: true, force: true });
  await mkdir(out, { recursive: true });

  /** @type {string[]} */
  const lines = [];
  let failures = 0;
  let captures = 0;
  for (const { zone, state } of selected) {
    if (state.demo === null) {
      lines.push(formatNoDemoLine(zone.name, state.name));
      failures += 1;
    }
  }
  const runnable = selected.filter(({ state }) => state.demo !== null);

  if (runnable.length > 0) {
    // Read the shell's Vite plugins, then replace the merged watch config
    // so no file watcher opens during a capture.
    const loaded = await loadConfigFromFile(
      { command: "serve", mode: "development" },
      path.join(shell, "vite.config.ts"),
      shell,
    );
    const config = loaded?.config ?? {};
    const vite = await createServer({
      ...config,
      configFile: false,
      root: shell,
      logLevel: "error",
      server: { ...config.server, port: 1430, strictPort: false, watch: null },
    });
    await vite.listen();
    const base = vite.resolvedUrls?.local[0];
    if (base === undefined) {
      await vite.close();
      throw new Error("Vite did not give a local address");
    }
    let browser;
    let benchContext;
    try {
      browser = await chromium.launch();
      benchContext = await browser.newContext();
      const bench = await benchContext.newPage();
      for (const { zone, state } of runnable) {
        for (const size of sizes) {
          for (const theme of themes) {
            const where = { zone: zone.name, state: state.name, size: size.name, theme };
            const mockupTargets = collectTargets(state.pairs, "mockup");
            const hudTargets = collectTargets(state.pairs, "hud");
            let mockupRun = null;
            let hudRun = null;
            try {
              mockupRun = await openMockupPage(browser, {
                mockupDir,
                script: MOCKUP_STATES[state.mockup],
                width: size.width,
                height: size.height,
                theme,
              });
              const mockupPng = await screenshot(mockupRun.page);
              const mockupValues = await measurePage(mockupRun.page, mockupTargets, PROPERTY_NAMES);
              const mockupErrors = [...mockupRun.errors];
              mockupRun.close();
              mockupRun = null;

              hudRun = await openHudPage(browser, {
                base,
                demo: state.demo,
                width: size.width,
                height: size.height,
                theme,
              });
              const hudPng = await screenshot(hudRun.page);
              const hudValues = await measurePage(hudRun.page, hudTargets, PROPERTY_NAMES);
              const hudErrors = [...hudRun.errors];
              hudRun.close();
              hudRun = null;

              for (const side of [
                { name: "mockup", errors: mockupErrors },
                { name: "HUD", errors: hudErrors },
              ]) {
                for (const message of side.errors) {
                  lines.push(formatErrorLine(zone.name, state.name, size.name, theme, `${side.name} ${scrub(message, base, mockupDir)}`));
                  failures += 1;
                }
              }

              const montage = await sideBySideCaptures(bench, {
                left: mockupPng,
                right: hudPng,
                title: `${zone.name}/${state.name} · ${size.name} · ${theme}`,
              });
              const folder = path.join(out, zone.name);
              await mkdir(folder, { recursive: true });
              const relative = `${zone.name}/${state.name}-${size.name}-${theme}.png`;
              await writeFile(path.join(out, relative), montage);
              lines.push(formatImageLine({ ...where, path: relative }));
              captures += 1;

              for (const one of state.pairs) {
                const mockupTarget = targetOf(one.mockup);
                const hudTarget = targetOf(one.hud);
                const mockupValue = mockupValues[targetKey(mockupTarget)];
                const hudValue = hudValues[targetKey(hudTarget)];
                if (mockupValue === null || mockupValue === undefined) {
                  lines.push(formatMissingLine({ ...where, pair: one.name, side: "mockup", target: mockupTarget }));
                  failures += 1;
                }
                if (hudValue === null || hudValue === undefined) {
                  lines.push(formatMissingLine({ ...where, pair: one.name, side: "HUD", target: hudTarget }));
                  failures += 1;
                }
                if (!mockupValue || !hudValue) continue;
                let mockupAnchor = null;
                let hudAnchor = null;
                if (one.anchor !== undefined) {
                  const mockupAnchorTarget = targetOf(one.anchor.mockup);
                  const hudAnchorTarget = targetOf(one.anchor.hud);
                  mockupAnchor = mockupValues[targetKey(mockupAnchorTarget)] ?? null;
                  hudAnchor = hudValues[targetKey(hudAnchorTarget)] ?? null;
                  if (mockupAnchor === null) {
                    lines.push(
                      formatMissingLine({
                        ...where,
                        pair: `${one.name}.anchor`,
                        side: "mockup",
                        target: mockupAnchorTarget,
                      }),
                    );
                    failures += 1;
                  }
                  if (hudAnchor === null) {
                    lines.push(
                      formatMissingLine({
                        ...where,
                        pair: `${one.name}.anchor`,
                        side: "HUD",
                        target: hudAnchorTarget,
                      }),
                    );
                    failures += 1;
                  }
                  if (mockupAnchor === null || hudAnchor === null) continue;
                }
                for (const property of one.props) {
                  const result = compareValue(
                    property,
                    resolveValue(mockupValue, property, mockupAnchor),
                    resolveValue(hudValue, property, hudAnchor),
                  );
                  lines.push(formatPropertyLine({ ...where, pair: one.name, property, result }));
                  if (!result.ok) failures += 1;
                }
              }
            } catch (error) {
              const message = scrub(errorMessage(error), base, mockupDir);
              lines.push(formatErrorLine(zone.name, state.name, size.name, theme, message));
              failures += 1;
            } finally {
              if (mockupRun !== null) await mockupRun.close().catch(() => {});
              if (hudRun !== null) await hudRun.close().catch(() => {});
            }
          }
        }
      }
    } finally {
      await benchContext?.close().catch(() => {});
      await browser?.close().catch(() => {});
      await vite.close().catch(() => {});
    }
  }

  lines.push(formatSummary(failures, captures));
  await writeFile(path.join(out, "report.txt"), `${lines.join("\n")}\n`);
  for (const line of lines) console.log(line);
  if (failures > 0) process.exitCode = 1;
}

/**
 * @param {any[]} pairs
 * @param {"mockup" | "hud"} side
 */
function collectTargets(pairs, side) {
  /** @type {Record<string, any>} */
  const targets = {};
  const add = (value) => {
    const target = targetOf(value);
    targets[targetKey(target)] = target;
  };
  for (const one of pairs) {
    add(one[side]);
    if (one.anchor !== undefined) add(one.anchor[side]);
  }
  return targets;
}

/**
 * @param {Record<string, any>} measured
 * @param {string} property
 * @param {Record<string, any> | null} anchor
 */
function resolveValue(measured, property, anchor) {
  if (anchor === null || !GEOMETRY.has(property)) return measured[property];
  if (property === "width" || property === "height") return measured[property];
  return measured[property] - anchor[property];
}

/**
 * @param {string} message
 * @param {string} base
 * @param {string} mockupDir
 */
function scrub(message, base, mockupDir) {
  return message
    .split(base)
    .join("<hud>/")
    .split(mockupDir)
    .join("<mockup>")
    .replaceAll(/\s+/g, " ")
    .trim();
}

/** @param {unknown} error */
function errorMessage(error) {
  return error instanceof Error ? error.message : String(error);
}
