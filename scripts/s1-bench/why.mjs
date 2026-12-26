// Replays failing requests with thinking on and prints the model's reasoning.
import { readFileSync } from "node:fs";
import { thisRequest } from "./this-request.mjs";
const base = process.argv[2];
const src = readFileSync(new URL("./tools-bench.mjs", import.meta.url), "utf8");
const SYSTEM = readFileSync(new URL("./prompt.txt", import.meta.url), "utf8");
const plugins = JSON.parse(readFileSync(new URL("./tools.json", import.meta.url), "utf8"));
const DESC = JSON.parse(readFileSync(new URL("./desc.json", import.meta.url), "utf8"));
const coreSrc = src.match(/const CORE = (\[[\s\S]*?\n\]);/)[1];
const KEYS = eval(src.match(/const KEYS = (\[.*?\]);/)[1]);
const empty = { type: "object", properties: {}, additionalProperties: false };
const CORE = eval(coreSrc);
const TOOLS = [...Object.values(plugins).flat(), ...CORE].map((t) => ({ type: "function", function: { ...t, description: DESC[t.name] ?? t.description } }));
for (const user of ["Laisse-moi tranquille un moment.", "Coupe ta voix, réponds-moi par écrit maintenant.", "Retiens que je suis végétarien.", "Qu'est-ce que cette erreur à l'écran veut dire ?"]) {
  const r = await fetch(`${base}/v1/chat/completions`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({
    model: "jarvis", messages: [{ role: "system", content: SYSTEM }, ...thisRequest(user)],
    chat_template_kwargs: { enable_thinking: true }, tools: TOOLS, max_tokens: 1500 }) });
  const m = (await r.json()).choices[0].message;
  console.log(`\n### « ${user} » → ${m.tool_calls?.map((c) => c.function.name).join(", ") || "no call"}\n${(m.reasoning_content ?? "").slice(0, 1200)}`);
}
