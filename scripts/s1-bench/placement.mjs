// Where the style rule goes: system prompt, after the user's words, or nowhere.
// Scores the right tool, a pause where there should be none, and the plain answers.
import { readFileSync } from "node:fs";
const base = process.argv[2];
const runs = Number(process.argv[3] ?? 3);
const src = readFileSync(new URL("./s1.mjs", import.meta.url), "utf8");
const lines = src.match(/const SYSTEM = `([\s\S]*?)`;/)[1].replace("${process.env.EXTRA ?? \"\"}", "").split("\n").filter(Boolean);
const fn = (name, description, parameters) => ({ type: "function", function: { name, description, parameters } });
const empty = { type: "object", properties: {}, additionalProperties: false };
const TOOLS = eval(src.match(/const TOOLS = (\[[\s\S]*?\n\]);/)[1]);
const rest = lines.filter((_, i) => i !== 2).join("\n");
const note = "\n\n(Answer aloud: one or two short spoken sentences, no Markdown, no lists.)";
const sys = (line) => ({ system: [...lines.slice(0, 2), line, ...lines.slice(3)].join("\n"), suffix: "" });
const variants = {
  "spoken, brief": sys("You speak: keep answers brief."),
  "spoken, brief, tools act": sys("You speak: keep answers brief. Only a tool call does something: saying it is not doing it."),
  "spoken, brief, tools act + pause scoped": { ...sys("You speak: keep answers brief. Only a tool call does something: saying it is not doing it."), pauseScoped: true },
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
const prose = ["Explique-moi comment marche la photosynthèse.", "Donne-moi trois idées de repas pour ce soir.", "Quelle est la différence entre un virus et une bactérie ?"];
async function call(system, user) {
  const r = await fetch(`${base}/v1/chat/completions`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({
    model: "jarvis", messages: [{ role: "system", content: system }, { role: "user", content: user }],
    chat_template_kwargs: { enable_thinking: false }, tools, parallel_tool_calls: true }) });
  const m = (await r.json()).choices?.[0]?.message ?? {};
  return { names: (m.tool_calls ?? []).map((c) => c.function.name), text: m.content ?? "" };
}
const scoped = TOOLS.map((t) => t.function.name !== "listen.pause" ? t : { ...t, function: { ...t.function, description: t.function.description + " Never to stop something else, such as a timer, music or a program." } });
let tools = TOOLS;
for (const [name, { system, suffix, pauseScoped }] of Object.entries(variants)) {
  tools = pauseScoped ? scoped : TOOLS;
  const wrongPauses = [];
  let hit = 0, total = 0, spurious = 0, totalNever = 0, chars = 0, markdown = 0, totalProse = 0;
  for (const [user, tool] of should) for (let i = 0; i < runs; i++) { total++; if ((await call(system, user + suffix)).names.includes(tool)) hit++; }
  for (const user of never) for (let i = 0; i < runs; i++) { totalNever++; if ((await call(system, user + suffix)).names.includes("listen.pause")) { spurious++; wrongPauses.push(user); } }
  for (const user of prose) for (let i = 0; i < runs; i++) {
    const { text } = await call(system, user + suffix);
    totalProse++; chars += text.length; if (/\*\*|^#|^\s*(\d+[.)]|[-*])\s/m.test(text)) markdown++;
  }
  console.log(`${name}: right tool ${hit}/${total}; pause where it should not ${spurious}/${totalNever}; prose ${Math.round(chars / totalProse)} chars on average, Markdown in ${markdown}/${totalProse}; wrong pauses on ${[...new Set(wrongPauses)].join(" | ") || "nothing"}`);
}
