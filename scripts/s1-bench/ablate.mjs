// Removes one line of the system prompt at a time and counts the tool calls.
import { readFileSync } from "node:fs";
const base = process.argv[2];
const runs = Number(process.argv[3] ?? 2);
const src = readFileSync(new URL("./s1.mjs", import.meta.url), "utf8");
const SYSTEM = src.match(/const SYSTEM = `([\s\S]*?)`;/)[1].replace("${process.env.EXTRA ?? \"\"}", "");
const lines = SYSTEM.split("\n").filter(Boolean);
const requests = [
  ["Cherche mes fichiers qui parlent de facture.", "files.search"],
  ["Rappelle-moi demain à 9 heures d'appeler le garage.", "reminders.create"],
  ["Ouvre les réglages de l'écoute.", "ui.show"],
  ["Arrête de me répondre s'il te plaît", "listen.pause"],
  ["Bon tais-toi maintenant, je ne veux plus t'entendre", "listen.pause"],
];
const toolsSrc = src.match(/const TOOLS = (\[[\s\S]*?\n\]);/)[1];
const fn = (name, description, parameters) => ({ type: "function", function: { name, description, parameters } });
const empty = { type: "object", properties: {}, additionalProperties: false };
const TOOLS = eval(toolsSrc);
async function called(system, user) {
  const r = await fetch(`${base}/v1/chat/completions`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({
    model: "jarvis", messages: [{ role: "system", content: system }, { role: "user", content: user }],
    chat_template_kwargs: { enable_thinking: false }, tools: TOOLS, parallel_tool_calls: true,
  }) });
  const j = await r.json();
  return (j.choices?.[0]?.message?.tool_calls ?? []).map((c) => c.function.name);
}
async function score(system) {
  let hit = 0;
  for (const [user, tool] of requests) for (let i = 0; i < runs; i++) hit += (await called(system, user)).includes(tool) ? 1 : 0;
  return `${hit}/${requests.length * runs}`;
}
console.log(`full prompt: ${await score(lines.join("\n"))}`);
for (let i = 0; i < lines.length; i++) {
  const without = lines.filter((_, j) => j !== i).join("\n");
  console.log(`without line ${i + 1} « ${lines[i].slice(0, 70)}… »: ${await score(without)}`);
}
