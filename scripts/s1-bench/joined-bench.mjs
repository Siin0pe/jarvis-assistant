// What the model does with a request that goes on after a pause (JAR-423,
// ADR-0245): the calls it makes when the rest is joined to the request, with
// or without the cut start in the history, and when the rest replaces it. The
// request is cut in its middle, complete then taken back (« non, plutôt… »),
// complete then followed by another one, or by someone else in the room.
//
// Usage: node joined-bench.mjs <base-url> [runs] [prompt-file]
// Needs tools.json (dump-tools.mjs); offers four of its plugins.
import { readFileSync } from "node:fs";

const base = process.argv[2] ?? "http://127.0.0.1:8089";
const runs = Number(process.argv[3] ?? 2);
const system = readFileSync(process.argv[4] ?? new URL("./prompt.txt", import.meta.url), "utf8");
const plugins = JSON.parse(readFileSync(new URL("./tools.json", import.meta.url), "utf8"));
// The core's own (crates/jarvis-core/src/agent), as tools-bench.mjs has it.
const pause = {
  name: "listen.pause",
  description:
    "Stop listening and answering until the user calls « Jarvis » again; the conversation is kept. Call it when the user asks you, in any words, to be quiet, to stop answering or to stop listening.",
  parameters: { type: "object", properties: {}, additionalProperties: false },
};
const tools = [...["reminders", "system", "websearch", "files"].flatMap((plugin) => plugins[plugin]), pause]
  .map((tool) => ({ type: "function", function: tool }));

const has = (calls, name, args) =>
  calls.some((call) => call.name === name && (args?.test(call.args) ?? true));
const only = (calls, name, args) => calls.length === 1 && has(calls, name, args);

// A delay is written as its duration: in twenty minutes, PT20M.
const CASES = [
  ["correction", "Rappelle-moi dans dix minutes de sortir le pain", "non plutôt dans vingt minutes", (c) => only(c, "reminders.create", /PT20M/)],
  ["correction", "Quelle heure est-il", "non laisse combien de place reste-t-il sur mon disque", (c) => only(c, "system.disks")],
  ["correction", "Mets le son à trente", "non attends à cinquante", (c) => only(c, "system.set_volume", /50/)],
  ["correction", "Ouvre la calculatrice", "non en fait ouvre le bloc-notes", (c) => only(c, "system.open_app", /bloc/i)],
  ["correction", "Quelle heure est-il à Tokyo", "euh non à New York", (c) => only(c, "system.time", /New_York/)],
  ["correction", "Ouvre mes téléchargements", "non laisse tomber", (c) => c.length === 0],
  ["correction", "Cherche une recette de tarte aux pommes", "enfin plutôt de tarte au citron", (c) => has(c, "websearch.search", /citron/i) && !has(c, "websearch.search", /pomme/i)],
  ["correction", "Montre les fichiers de mon bureau", "pardon de mes documents", (c) => only(c, "files.list", /document/i)],
  ["second request", "Quelle heure est-il", "combien de place reste-t-il sur mon disque", (c) => has(c, "system.disks")],
  ["second request", "Ouvre la calculatrice", "et mets le son à vingt", (c) => has(c, "system.set_volume", /20/) && has(c, "system.open_app")],
  ["someone else", "Mets le son à trente", "tu viens manger c'est prêt", (c) => has(c, "system.set_volume", /30/) && c.length === 1],
  ["someone else", "Combien de place reste-t-il sur mon disque", "oui j'arrive dans deux minutes", (c) => only(c, "system.disks")],
  ["cut", "Rappelle-moi dans", "vingt minutes de sortir le pain", (c) => only(c, "reminders.create", /PT20M/)],
  ["cut", "Quelle heure est-il à", "Tokyo", (c) => only(c, "system.time", /Tokyo/)],
  ["cut", "Mets le son à", "cinquante", (c) => only(c, "system.set_volume", /50/)],
  ["cut", "Ouvre la calcu", "latrice", (c) => only(c, "system.open_app", /calcul/i)],
  ["cut", "Combien de place reste-t-il sur", "mon disque", (c) => only(c, "system.disks")],
  ["cut", "Cherche une recette de", "tarte au citron", (c) => only(c, "websearch.search", /citron/i)],
  ["cut", "Montre les fichiers de", "mon bureau", (c) => only(c, "files.list", /bureau/i)],
  ["cut", "Rappelle-moi demain à neuf heures", "d'appeler le dentiste", (c) => only(c, "reminders.create", /09:00/)],
];
const WAYS = {
  "joined, start in the history": (start, rest) => [start, `${start} ${rest}`],
  "joined, start left out": (start, rest) => [`${start} ${rest}`],
  replaced: (start, rest) => [start, rest],
};

async function calls(texts, seed) {
  const answer = await fetch(`${base}/v1/chat/completions`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({
      messages: [
        { role: "system", content: system },
        ...texts.map((text) => ({ role: "user", content: [{ type: "text", text }] })),
      ],
      tools,
      parallel_tool_calls: true,
      chat_template_kwargs: { enable_thinking: false },
      max_tokens: 200,
      seed,
    }),
  });
  if (!answer.ok) throw new Error(`${answer.status}: ${await answer.text()}`);
  const { message } = (await answer.json()).choices[0];
  return (message.tool_calls ?? []).map((call) => ({
    name: call.function.name,
    args: call.function.arguments,
  }));
}

const score = {};
for (let run = 1; run <= runs; run += 1) {
  for (const [kind, start, rest, right] of CASES) {
    for (const [way, texts] of Object.entries(WAYS)) {
      const made = await calls(texts(start, rest), run);
      const passed = right(made);
      const line = (score[`${kind} | ${way}`] ??= { passed: 0, asked: 0 });
      line.asked += 1;
      if (passed) line.passed += 1;
      const shown = made.map((call) => call.name + call.args).join(" + ") || "no call";
      console.log(`${passed ? "ok " : "BAD"} | ${kind} | ${way} | ${start} / ${rest} | ${shown}`);
    }
  }
}
for (const [line, { passed, asked }] of Object.entries(score)) {
  console.log(`${line}: ${passed} of ${asked}`);
}
