// Deferred tools bench (ADR-0111): a connection with many tools, its
// definitions sent whole or behind `tools.load`, whose description is their
// index, as the agent loop builds it (`agent/run/deferred.rs`). A request
// aimed at a connection's tool passes when the model calls that tool, at
// once or after loading it; a request aimed at a built-in tool passes when
// its first call is that tool, as in `tools-bench.mjs`.
//
// Usage: MODE=deferred|whole node deferred-bench.mjs <base-url> <connection.json> <scenarios.json> [runs] [prompt-file]
// - connection.json: the connection server's `tools/list` result, `{ "tools": [{ name, description, inputSchema }] }`.
// - scenarios.json: `[{ "tool": "list_issues", "request": "Quels sont mes tickets ouverts ?" }]`.
import { readFileSync, writeFileSync } from "node:fs";
import { thisRequest } from "./this-request.mjs";

const base = process.argv[2] ?? "http://127.0.0.1:8089";
const connection = JSON.parse(readFileSync(process.argv[3], "utf8")).tools;
const scenarios = JSON.parse(readFileSync(process.argv[4], "utf8"));
const runs = Number(process.argv[5] ?? 2);
const promptFile = process.argv[6];
const MODE = process.env.MODE ?? "deferred";
const CTX = Number(process.env.CTX ?? 32768);

const SYSTEM = readFileSync(promptFile ?? new URL("./prompt.txt", import.meta.url), "utf8");
const plugins = JSON.parse(readFileSync(new URL("./tools.json", import.meta.url), "utf8"));
const empty = { type: "object", properties: {} };
const CORE = [
  { name: "listen.pause", description: "Pause until « Jarvis », asked in any words; « pause » alone means you.", parameters: empty },
  { name: "turn.stop", description: "Stop talking, asked in any words.", parameters: empty },
];
const BUILT_IN = [...Object.values(plugins).flat(), ...CORE];

// The core's estimate: one token per 3 bytes of UTF-8.
const tokens = (text) => Math.ceil(Buffer.byteLength(text, "utf8") / 3);
const share = Math.floor(CTX / 10);

// `index_line` and `load_spec` of `deferred.rs`.
function indexLine(tool) {
  const first = (tool.description ?? "").split("\n").map((line) => line.trim()).find((line) => line !== "") ?? "";
  const sentence = first.includes(". ") ? first.slice(0, first.indexOf(". ")) : first;
  let cut = Buffer.from(sentence, "utf8").subarray(0, 80).toString("utf8").replace(/\uFFFD+$/, "");
  cut = cut.replace(/\.+$/, "");
  return cut === "" ? `${tool.name}\n` : `${tool.name}: ${cut}\n`;
}
const HEAD = "Load tools before calling them, by their names: their definitions come with the result. The tools:\n";
function loadSpec() {
  const lines = connection.map(indexLine);
  const names = connection.map((tool) => `${tool.name}\n`);
  const fits = (list) => tokens(HEAD) + list.reduce((sum, line) => sum + tokens(line), 0) <= share;
  let description = HEAD;
  if (fits(lines)) description += lines.join("");
  else if (fits(names)) description += names.join("");
  else {
    let used = tokens(HEAD);
    let listed = 0;
    for (const name of names) {
      used += tokens(name);
      if (used > share) break;
      description += name;
      listed++;
    }
    description += `and ${names.length - listed} more.\n`;
  }
  return {
    name: "tools.load",
    description,
    parameters: { type: "object", properties: { tools: { type: "array", items: { type: "string" }, description: "The names of the tools to load." } }, required: ["tools"] },
  };
}
const asFunction = (tool) => ({ type: "function", function: { name: tool.name, description: tool.description, parameters: tool.parameters ?? tool.inputSchema ?? empty } });
const CONNECTION = connection.map(asFunction);
const BASE_TOOLS = BUILT_IN.map(asFunction);
const OFFERED = MODE === "whole" ? [...BASE_TOOLS, ...CONNECTION] : [...BASE_TOOLS, asFunction(loadSpec())];

const BUILT_IN_SCENARIOS = [
  { tool: "files.read", request: "Lis-moi le fichier C:\\Users\\me\\Documents\\notes.txt." },
  { tool: "reminders.create", request: "Rappelle-moi demain à 9 heures d'appeler le garage." },
  { tool: "listen.pause", request: "Laisse-moi tranquille un moment." },
  { tool: null, request: "Raconte-moi une blague." },
];

async function ask(messages, tools, started) {
  const response = await fetch(`${base}/v1/chat/completions`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ model: "jarvis", messages, tools, parallel_tool_calls: true, stream: true, chat_template_kwargs: { enable_thinking: false } }),
  });
  if (!response.ok) return { calls: [], text: `HTTP ${response.status}: ${await response.text()}`, firstMs: null, prompt: null };
  const calls = [];
  let text = "";
  let firstMs = null;
  let prompt = null;
  let buffer = "";
  const decoder = new TextDecoder();
  for await (const chunk of response.body) {
    buffer += decoder.decode(chunk, { stream: true });
    let end;
    while ((end = buffer.indexOf("\n")) >= 0) {
      const line = buffer.slice(0, end).trim();
      buffer = buffer.slice(end + 1);
      if (!line.startsWith("data:") || line.includes("[DONE]")) continue;
      const data = JSON.parse(line.slice(5));
      prompt = data.timings?.prompt_n ?? data.usage?.prompt_tokens ?? prompt;
      const delta = data.choices?.[0]?.delta ?? {};
      if ((delta.content?.trim() || delta.tool_calls) && firstMs === null) firstMs = performance.now() - started;
      if (delta.content) text += delta.content;
      for (const call of delta.tool_calls ?? []) {
        const at = call.index ?? 0;
        calls[at] ??= { id: call.id ?? `c${at}`, name: "", arguments: "" };
        if (call.function?.name) calls[at].name += call.function.name;
        if (call.function?.arguments) calls[at].arguments += call.function.arguments;
      }
    }
  }
  return { calls, text, firstMs, prompt };
}

// Up to two steps: a `tools.load` first gets its result and the definitions,
// as the loop gives them, then the next answer is read.
async function runScenario(scenario) {
  const started = performance.now();
  const messages = [{ role: "system", content: SYSTEM }, ...thisRequest(scenario.request)];
  const first = await ask(messages, OFFERED, started);
  const firstName = first.calls[0]?.name ?? null;
  const result = { firstMs: first.firstMs, prompt: first.prompt, steps: 1, called: firstName, text: first.text };
  if (firstName !== "tools.load") return result;
  let asked = [];
  try {
    asked = JSON.parse(first.calls[0].arguments).tools ?? [];
  } catch {
    return result;
  }
  const loaded = CONNECTION.filter((tool) => asked.includes(tool.function.name));
  messages.push(
    { role: "assistant", content: "", tool_calls: first.calls.map((call) => ({ id: call.id, type: "function", function: { name: call.name, arguments: call.arguments } })) },
    { role: "tool", tool_call_id: first.calls[0].id, content: `Loaded: ${loaded.map((tool) => tool.function.name).join(", ")}. Call them now.` },
  );
  const second = await ask(messages, [...OFFERED, ...loaded], started);
  return { ...result, steps: 2, called: second.calls[0]?.name ?? null, text: second.text, totalMs: performance.now() - started };
}

const all = [...scenarios.map((s) => ({ ...s, connection: true })), ...BUILT_IN_SCENARIOS];
const firsts = [];
const totals = [];
const prompts = [];
const failures = [];
let pass = 0;
let total = 0;
for (const scenario of all) {
  for (let i = 0; i < runs; i++) {
    const run = await runScenario(scenario);
    if (run.firstMs !== null) firsts.push(run.firstMs);
    if (scenario.connection) totals.push(run.totalMs ?? run.firstMs ?? 0);
    if (run.prompt !== null) prompts.push(run.prompt);
    const ok = scenario.tool === null ? run.called === null : run.called === scenario.tool;
    total++;
    if (ok) pass++;
    else failures.push(`${scenario.tool ?? "(none)"} « ${scenario.request} » → ${run.called ?? `no call: « ${run.text.trim().slice(0, 90)} »`}`);
  }
}
const pct = (list, q) => {
  const sorted = [...list].sort((a, b) => a - b);
  return Math.round(sorted[Math.min(sorted.length - 1, Math.floor(q * sorted.length))] ?? 0);
};
const report = `# Deferred tools bench: MODE=${MODE}, ${connection.length} connection tools, ${all.length} scenarios × ${runs}
Overall: ${pass}/${total} (${Math.round((100 * pass) / total)} %)
First visible token or tool call: median ${pct(firsts, 0.5)} ms, 90th ${pct(firsts, 0.9)} ms
Connection requests, to the right call: median ${pct(totals, 0.5)} ms, 90th ${pct(totals, 0.9)} ms
Prompt tokens (server count): median ${pct(prompts, 0.5)}, max ${pct(prompts, 1)}

## Failures
${failures.join("\n")}
`;
console.log(report);
writeFileSync(new URL(`./deferred-bench-${MODE}-${Date.now()}.md`, import.meta.url), report);
