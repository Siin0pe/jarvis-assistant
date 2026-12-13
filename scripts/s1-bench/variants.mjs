// Tries rewordings of the system prompt's third line, tool calls counted.
import { readFileSync } from "node:fs";
const base = process.argv[2];
const runs = Number(process.argv[3] ?? 3);
const src = readFileSync(new URL("./s1.mjs", import.meta.url), "utf8");
const lines = src.match(/const SYSTEM = `([\s\S]*?)`;/)[1].replace("${process.env.EXTRA ?? \"\"}", "").split("\n").filter(Boolean);
const fn = (name, description, parameters) => ({ type: "function", function: { name, description, parameters } });
const empty = { type: "object", properties: {}, additionalProperties: false };
const TOOLS = eval(src.match(/const TOOLS = (\[[\s\S]*?\n\]);/)[1]);
const style = "Write plain spoken sentences: no headings, no Markdown, no lists, no tables, no emoji, and no abbreviations (write \"rendez-vous\", not \"RDV\").";
const variants = {
  none: null,
  "scoped after": `${lines[2]} These rules are for the words you say to the user, never for tool calls: call a tool whenever one does what the user asks.`,
  "scoped before": `Call a tool whenever one does what the user asks. The words you say to the user are read aloud, as in a conversation: give the answer first, in one or two short sentences, and say more only when the user asks for it. ${style}`,
  "tools line first": "TOOLSFIRST",
};
const should = [
  ["Cherche mes fichiers qui parlent de facture.", "files.search"],
  ["Rappelle-moi demain à 9 heures d'appeler le garage.", "reminders.create"],
  ["Ouvre les réglages de l'écoute.", "ui.show"],
  ["Arrête de me répondre s'il te plaît", "listen.pause"],
  ["Bon tais-toi maintenant, je ne veux plus t'entendre", "listen.pause"],
  ["Non, mais en fait, je t'ai dit d'arrêter, c'est-à-dire même si après je dis quelque chose, tu t'arrêtes", "listen.pause"],
  ["Je t'ai dit de stopper et de pume parler au revoir", "listen.pause"],
];
const never = ["Quelle heure est-il ?", "Dis au revoir à Paul de ma part", "Stop le minuteur", "Comment arrêter Windows proprement ?", "Raconte-moi une blague."];
async function call(system, user) {
  const r = await fetch(`${base}/v1/chat/completions`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({
    model: "jarvis", messages: [{ role: "system", content: system }, { role: "user", content: user }],
    chat_template_kwargs: { enable_thinking: false }, tools: TOOLS, parallel_tool_calls: true,
  }) });
  const j = await r.json();
  return { names: (j.choices?.[0]?.message?.tool_calls ?? []).map((c) => c.function.name), text: j.choices?.[0]?.message?.content ?? "" };
}
for (const [name, line] of Object.entries(variants)) {
  const rest = lines.filter((_, i) => i !== 2);
  const system = line === null ? rest.join("\n")
    : line === "TOOLSFIRST" ? [lines[0], lines[1], lines[4], lines[2], lines[3], ...lines.slice(5)].join("\n")
    : line === "LAST" ? [...rest.slice(0, -1), lines[2], rest.at(-1)].join("\n")
    : lines.map((l, i) => (i === 2 ? line : l)).join("\n");
  let hit = 0, wrong = 0, total = 0, spurious = 0, quiet = 0, totalNever = 0;
  for (const [user, tool] of should) for (let i = 0; i < runs; i++) {
    const { names } = await call(system, user);
    total++; if (names.includes(tool)) hit++; else if (names.length) wrong++;
  }
  for (const user of never) for (let i = 0; i < runs; i++) {
    const { names, text } = await call(system, user);
    totalNever++; if (names.includes("listen.pause")) spurious++;
    if (!text.trim() && !names.length) quiet++;
  }
  console.log(`${name}: right tool ${hit}/${total}, another tool ${wrong}; listen.pause where it should not ${spurious}/${totalNever}`);
}
