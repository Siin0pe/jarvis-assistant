#!/usr/bin/env node
// Drives the development build of Jarvis as a person testing it would
// (Windows): it starts the app on a data folder of its own, writes to it,
// clicks, reads the screen, takes captures, and closes it.
//
//   node scripts/dev/tester.mjs start [--fresh] [--voice]
//   node scripts/dev/tester.mjs say "<text>" ["<text>" ...] [--accept]
//   node scripts/dev/tester.mjs text                 what the window says
//   node scripts/dev/tester.mjs click "<label>"      a button, by its label
//   node scripts/dev/tester.mjs screen <file.png>    a capture of the window
//   node scripts/dev/tester.mjs send '<command>'     one protocol command, as JSON
//   node scripts/dev/tester.mjs stop
//
// - The data folder is never the user's: JARVIS_TESTER_DIR, or
//   `jarvis-tester` in the temporary folder. `--fresh` empties it first.
// - The models are hard links to the installed ones: no copy, no download,
//   and deleting the folder leaves the originals.
// - Without `--voice`, Jarvis neither listens nor speaks: no wake word, the
//   microphone muted, answers as text.
// - `say` refuses a confirmation card, unless `--accept` is given.
// - `stop` ends only the processes `start` started.
//
// - While it runs, the window's debugging port (9333) listens on this
//   machine only: any program of the session can drive the test Jarvis.
//
// It needs a debug build of the app and of its plugins, the 8 GB profile's
// model installed, and JARVIS_LLAMA_SERVER (docs/setup.md). Node's standard
// library only.
import { spawn, spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { DatabaseSync } from "node:sqlite";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";

const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const DATA = path.resolve(process.env.JARVIS_TESTER_DIR || path.join(os.tmpdir(), "jarvis-tester"));
const INSTALLED = path.join(process.env.LOCALAPPDATA ?? "", "Jarvis");
const MARK = path.join(DATA, "tester.json");
const PAGE = "http://localhost:1420";
const DEBUG_PORT = 9333;
const MODEL = "Qwen3.5-9B-Q4_K_M.gguf";
const config = (voice) => `onboarding = "done"
autostartAsked = true
activeProfile = "8gb"

[settings]
language = "fr"
wakeWord = ${voice}
voiceOutput = ${voice}

[[profiles]]
name = "8gb"
kind = "light"
baseUrl = "http://127.0.0.1:8080"
model = "${MODEL}"
mmproj = "mmproj-F16.gguf"
modelId = "qwen3.5-9b-q4-k-m"
mmprojId = "qwen3.5-9b-mmproj"
ctxSize = 32768
local = true
`;

const fail = (message) => {
  console.error(message);
  process.exit(1);
};
const answers = (url) => fetch(url, { signal: AbortSignal.timeout(1500) }).then((r) => r.ok, () => false);
const saved = () => (fs.existsSync(MARK) ? JSON.parse(fs.readFileSync(MARK, "utf8")) : null);
const alive = (name) => spawnSync("tasklist", ["/FI", `IMAGENAME eq ${name}`, "/NH"], { encoding: "utf8" }).stdout.includes(name);

/** Waits until `ready` gives a value, for `seconds` at most. */
async function until(seconds, ready) {
  for (const end = Date.now() + seconds * 1000; Date.now() < end; await sleep(500)) {
    const value = await ready();
    if (value) return value;
  }
  return null;
}

function linkModels() {
  const from = path.join(INSTALLED, "models");
  for (const file of fs.readdirSync(from, { recursive: true })) {
    const source = path.join(from, file);
    const target = path.join(DATA, "models", file);
    // `.lock` at the root is the installation's own lock, not a model; a
    // `.part` is a download that goes on in place, through the link too.
    if (file.startsWith(".") || file.endsWith(".part") || !fs.statSync(source).isFile() || fs.existsSync(target)) continue;
    fs.mkdirSync(path.dirname(target), { recursive: true });
    fs.linkSync(source, target);
  }
}

/** Calls the debugging protocol on Jarvis's main window. */
async function page(method, params) {
  const listed = await fetch(`http://127.0.0.1:${DEBUG_PORT}/json`).catch(() => {
    throw new Error("the test Jarvis is not open: start it first");
  });
  const pages = await listed.json();
  for (const { type, webSocketDebuggerUrl } of pages) {
    if (type !== "page") continue;
    const socket = new WebSocket(webSocketDebuggerUrl);
    await new Promise((open, error) => Object.assign(socket, { onopen: open, onerror: error }));
    const call = (id, name, args) =>
      new Promise((done) => {
        socket.addEventListener("message", ({ data }) => {
          const answer = JSON.parse(data);
          if (answer.id === id) done(answer.result);
        });
        socket.send(JSON.stringify({ id, method: name, params: args }));
      });
    try {
      const label = await call(1, "Runtime.evaluate", { expression: "window.__TAURI_INTERNALS__?.metadata?.currentWindow?.label" });
      if (label?.result?.value === "main") return await call(2, method, params);
    } finally {
      socket.close();
    }
  }
  return null;
}

async function js(expression) {
  const answer = await page("Runtime.evaluate", { expression, awaitPromise: true, returnByValue: true });
  if (answer?.exceptionDetails) throw new Error(answer.exceptionDetails.exception?.description ?? answer.exceptionDetails.text);
  return answer?.result?.value ?? null;
}

const send = (command) => js(`window.__TAURI_INTERNALS__.invoke("command", { command: ${JSON.stringify(command)} })`);
const card = () => js(`document.querySelector(".card[role=dialog]")?.innerText ?? null`);
const click = (label) =>
  js(`(() => {
    const wanted = ${JSON.stringify(label.toLowerCase())};
    const names = (b) => [b.innerText, b.ariaLabel, b.title].map((n) => (n ?? "").trim().toLowerCase());
    const buttons = [...document.querySelectorAll("button, [role=button], [role=switch], [role=tab], a")];
    const button = buttons.find((b) => names(b).includes(wanted)) ?? buttons.find((b) => names(b).some((n) => n.includes(wanted)));
    button?.click();
    return button ? names(button).find(Boolean) : null;
  })()`);

/** The last turn stored, or null. */
function lastTurn() {
  const file = path.join(DATA, "jarvis.db");
  if (!fs.existsSync(file)) return null;
  const db = new DatabaseSync(file, { readOnly: true });
  try {
    const row = db.prepare("select t.data from turns t join sessions s on s.id = t.session_id order by s.created_at_ms desc, t.position desc limit 1").get();
    return row ? JSON.parse(row.data) : null;
  } finally {
    db.close();
  }
}

async function start(flags) {
  // Only a folder this script made is emptied: its mark says so. First of
  // all checks, so that nothing else runs on someone else's folder.
  const emptied = flags.has("--fresh") && fs.existsSync(DATA);
  if (emptied && !saved()) fail(`${DATA} was not made by this script: not emptied`);
  if (process.platform !== "win32") fail("Windows only");
  if (alive("jarvis-shell.exe")) fail("a Jarvis already runs: close it first");
  const app = path.join(REPO, "target/debug/jarvis-shell.exe");
  if (!fs.existsSync(app)) fail("no debug build: cargo build -p jarvis-shell, and the plugins");
  if (!process.env.JARVIS_LLAMA_SERVER) fail("JARVIS_LLAMA_SERVER is not set (docs/setup.md)");
  const models = path.join(INSTALLED, "models");
  const installed = fs.existsSync(models) && fs.readdirSync(models, { recursive: true }).some((file) => path.basename(file) === MODEL);
  if (!installed) fail(`the installed Jarvis has no ${MODEL}: install that model first`);
  if (emptied) fs.rmSync(DATA, { recursive: true });
  fs.mkdirSync(DATA, { recursive: true });
  if (!saved()) fs.writeFileSync(MARK, "{}");
  linkModels();
  const voice = flags.has("--voice");
  if (!fs.existsSync(path.join(DATA, "config.toml"))) fs.writeFileSync(path.join(DATA, "config.toml"), config(voice));

  const run = (program, args, env = {}, cwd = REPO) => {
    const child = spawn(program, args, { cwd, env: { ...process.env, ...env }, detached: true, stdio: "ignore", windowsHide: true });
    child.unref();
    return child.pid;
  };
  const pids = {};
  const record = () => fs.writeFileSync(MARK, JSON.stringify(pids));
  if (!(await answers(PAGE))) pids["node.exe"] = run(process.execPath, [path.join(REPO, "node_modules/vite/bin/vite.js")], {}, path.join(REPO, "crates/jarvis-shell"));
  record();
  if (!(await until(30, () => answers(PAGE)))) fail(`the interface does not answer on ${PAGE}`);
  pids["jarvis-shell.exe"] = run(app, [], {
    JARVIS_DATA_DIR: DATA,
    JARVIS_PLUGINS_DIR: path.join(REPO, "plugins"),
    WEBVIEW2_USER_DATA_FOLDER: path.join(DATA, "webview"),
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${DEBUG_PORT} --remote-debugging-address=127.0.0.1`,
  });
  record();
  const window = await until(40, () => js("document.body.innerText.length > 0").catch(() => null));
  if (!window) fail(`the window did not open: see ${path.join(DATA, "logs", "jarvis.log")}`);
  if (!voice) await send({ type: "voice.mute", muted: true });
  const ready = await until(60, () => answers("http://127.0.0.1:8080/health"));
  console.log(`Jarvis is open, model ${ready ? "ready" : "NOT ready"}, data in ${DATA}`);
}

async function say(texts, accept) {
  for (const text of texts) {
    const before = lastTurn()?.id;
    console.log(`\n« ${text} »`);
    await send({ type: "turn.submit", text, attachments: null });
    const turn = await until(120, async () => {
      const shown = await card();
      if (shown) {
        const label = accept ? "accepted" : "refused";
        console.log(`  CARD (${label}): ${shown.replaceAll("\n", " | ")}`);
        // The card's buttons are in a fixed order: accept, refuse, always.
        await js(`document.querySelectorAll(".card[role=dialog] button")[${accept ? 0 : 1}]?.click()`);
        await until(5, async () => (await card()) !== shown);
      }
      const last = lastTurn();
      return last && last.id !== before && last.status !== "running" ? last : null;
    });
    if (!turn) {
      console.log("  no finished answer after 120 s");
      continue;
    }
    turn.toolCalls?.forEach((call, i) => console.log(`  ${call.tool} ${JSON.stringify(call.arguments).slice(0, 200)} → ${turn.toolResults?.[i]?.outcome ?? "?"}`));
    console.log(`  [${turn.status}] ${turn.output}`);
  }
}

function stop() {
  const pids = saved();
  if (!pids) fail("nothing was started by this script");
  for (const [name, pid] of Object.entries(pids)) {
    // An id Windows gave to another program since is not ended.
    const found = spawnSync("tasklist", ["/FI", `PID eq ${pid}`, "/NH"], { encoding: "utf8" }).stdout.includes(name);
    if (found) spawnSync("taskkill", ["/PID", String(pid), "/T", "/F"]);
    console.log(`${name} ${found ? "closed" : "was already closed"}`);
  }
  fs.writeFileSync(MARK, "{}");
}

process.on("uncaughtException", (error) => fail(error.message));

const [action, ...rest] = process.argv.slice(2);
const flags = new Set(rest.filter((r) => r.startsWith("--")));
const values = rest.filter((r) => !r.startsWith("--"));
switch (action) {
  case "start":
    await start(flags);
    break;
  case "say":
    await say(values, flags.has("--accept"));
    break;
  case "text":
    console.log(await js("document.body.innerText"));
    break;
  case "click":
    console.log((await click(values[0] ?? "")) ?? "no such button");
    break;
  case "screen":
    fs.writeFileSync(values[0], Buffer.from((await page("Page.captureScreenshot", { format: "png" })).data, "base64"));
    break;
  case "send":
    console.log(JSON.stringify(await send(JSON.parse(values[0]))));
    break;
  case "stop":
    stop();
    break;
  default:
    fail("start | say | text | click | screen | send | stop (see the top of this file)");
}
