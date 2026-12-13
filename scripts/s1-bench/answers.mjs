import { readFileSync } from "node:fs";
const base = process.argv[2];
const src = readFileSync(new URL("./s1.mjs", import.meta.url), "utf8");
const lines = src.match(/const SYSTEM = `([\s\S]*?)`;/)[1].replace("${process.env.EXTRA ?? \"\"}", "").split("\n").filter(Boolean);
const fn = (name, description, parameters) => ({ type: "function", function: { name, description, parameters } });
const empty = { type: "object", properties: {}, additionalProperties: false };
const TOOLS = eval(src.match(/const TOOLS = (\[[\s\S]*?\n\]);/)[1]);
for (const [name, system] of [["with line 3", lines.join("\n")], ["without line 3", lines.filter((_, i) => i !== 2).join("\n")]]) {
  console.log(`\n### ${name}`);
  for (const user of ["Explique-moi comment marche la photosynthèse.", "Donne-moi trois idées de repas pour ce soir.", "Quelle est la différence entre un virus et une bactérie ?"]) {
    const r = await fetch(`${base}/v1/chat/completions`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({
      model: "jarvis", messages: [{ role: "system", content: system }, { role: "user", content: user }],
      chat_template_kwargs: { enable_thinking: false }, tools: TOOLS }) });
    const text = (await r.json()).choices[0].message.content ?? "";
    console.log(`- « ${user} » (${text.length} chars, markdown ${/[*#]|^\s*[-\d]+[.)]?\s/m.test(text) ? "yes" : "no"}): ${text.replace(/\n+/g, " ⏎ ").slice(0, 260)}`);
  }
}
