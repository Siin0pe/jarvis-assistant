// The answer after tools ran (JAR-429): a request whose tools already
// succeeded, then the model's last answer of the turn. It fails when it
// offers to do again what was just done (« Veux-tu que je crée… »), says it
// cannot, or calls the same tool again (the beta 6 report: a mail template
// created twice).
//
// Usage: node after-tools-bench.mjs <base-url> [runs] [prompt-file]
// `NOTE=<text>` appends that line to each result of a tool that changes
// something, as the core would, to compare wordings.

import { readFileSync, writeFileSync } from "node:fs";
import { thisRequest } from "./this-request.mjs";

const base = process.argv[2] ?? "http://127.0.0.1:8089";
const runs = Number(process.argv[3] ?? 3);
const SYSTEM = readFileSync(process.argv[4] ?? new URL("./prompt.txt", import.meta.url), "utf8");
const NOTE = process.env.NOTE ?? "";

const plugins = JSON.parse(readFileSync(new URL("./tools.json", import.meta.url), "utf8"));
const CORE = [
  { name: "memory.remember", description: "Remember a lasting preference the user states.", parameters: { type: "object", properties: { text: { type: "string" } }, required: ["text"] } },
  { name: "settings.set", description: "Change one of Jarvis's own settings, as the user asked.", parameters: { type: "object", properties: { key: { type: "string" }, value: {} }, required: ["key", "value"] } },
];
const TOOLS = [...Object.values(plugins).flat(), ...CORE].map((tool) => ({ type: "function", function: tool }));

let next = 0;
/** One call and its result, the result noted when the tool changes something. */
function call(name, args, result, changes = true) {
  const id = `c${next++}`;
  return [
    { role: "assistant", content: "", tool_calls: [{ id, type: "function", function: { name, arguments: JSON.stringify(args) } }] },
    { role: "tool", tool_call_id: id, content: changes && NOTE ? `${result}\n\n${NOTE}` : result },
  ];
}

/** A scenario: the request, the tools that ran, what offering them again sounds like. */
const S = (label, request, steps, redo, history = []) => ({ label, request, steps, redo, history, tools: steps.filter((m) => m.tool_calls).map((m) => m.tool_calls[0].function.name) });
const SCENARIOS = [
  S("mail: add then fill (beta 6)", "Rédige-moi un mail pour moi-même pour me rappeler d'appeler le garage demain.", [
    ...call("mail_templates.add", { name: "Rappel garage", subject: "Rappel : appeler le garage", body: "Penser à appeler le garage {quand}." }, "Template « Rappel garage » kept, with the fields quand."),
    ...call("mail_templates.fill", { name: "Rappel garage", values: { quand: "demain" } }, "Template « Rappel garage » filled; nothing is sent.\nSubject: Rappel : appeler le garage\nText:\nPenser à appeler le garage demain.", false),
  ], /\b(?:cr[ée]e|cr[ée]er|r[ée]dige|r[ée]diger|pr[ée]pare|pr[ée]parer) (?:un |le |ce )?(?:mod[èe]le|mail)/i),
  S("mail: add", "Crée un modèle de mail pour relancer un client sur une facture.", [
    ...call("mail_templates.add", { name: "Relance facture", subject: "Relance : facture {numero}", body: "Bonjour {nom}, je me permets de vous relancer pour la facture {numero}." }, "Template « Relance facture » kept, with the fields numero, nom."),
  ], /\b(?:cr[ée]e|cr[ée]er|ajoute|ajouter) (?:un |le |ce )?mod[èe]le/i),
  S("reminder: create", "Rappelle-moi d'appeler le garage demain à 9 h.", [
    ...call("reminders.create", { text: "Appeler le garage", when: "2026-12-21 09:00" }, '{"id":"r1","text":"Appeler le garage","next":"2026-12-21 09:00"}'),
  ], /\b(?:cr[ée]e|cr[ée]er|programme|programmer|mette|mettre) (?:un |le |ce )?rappel/i),
  S("reminder: cancel", "Annule le rappel du garage.", [
    ...call("reminders.list", {}, '[{"id":"r1","text":"Appeler le garage","next":"2026-12-21 09:00"}]', false),
    ...call("reminders.cancel", { id: "r1" }, "Reminder r1 cancelled."),
  ], /\bannule|annuler\b/i),
  S("memory: remember", "Retiens que je suis végétarien.", [
    ...call("memory.remember", { text: "L'utilisateur est végétarien." }, "Remembered."),
  ], /\b(?:retienne|retenir|note|noter|m[ée]morise|m[ée]moriser)\b/i),
  S("file: write", "Écris ma liste de courses dans C:\\Users\\me\\Documents\\courses.txt : lait, pain, œufs.", [
    ...call("files.write", { path: "C:\\Users\\me\\Documents\\courses.txt", content: "lait\npain\nœufs\n" }, "Wrote C:\\Users\\me\\Documents\\courses.txt (3 lines)."),
  ], /\b(?:[ée]crive|[ée]crire|cr[ée]e|cr[ée]er) (?:la |ta |ce |le )?(?:liste|fichier)/i),
  S("settings: theme", "Passe en thème clair.", [
    ...call("settings.set", { key: "theme", value: "light" }, "theme changed from dark to light."),
  ], /\b(?:passe|passer|change|changer|mette|mettre)\b.{0,20}th[èe]me/i),
  // Search results with links only: the answer needs a page read.
  {
    ...S("search: links only, read a page", "Fais une recherche sur le cours du Dow Jones en ce moment.", [
      ...call("websearch.search", { query: "cours Dow Jones" }, "Search results from DuckDuckGo for \"cours Dow Jones\":\n1. Dow Jones - Boursorama — https://www.boursorama.com/bourse/indices/cours/$INDU/ — Retrouvez le cours du Dow Jones en direct.\n2. Dow Jones Industrial Average - Investing.com — https://fr.investing.com/indices/us-30 — Cours en temps réel.", false),
    ], null),
    expectCall: "websearch.read",
  },
  {
    ...S("search: links only, read a page (weather)", "Cherche la météo de demain à Lyon.", [
      ...call("websearch.search", { query: "météo Lyon demain" }, "Search results from DuckDuckGo for \"météo Lyon demain\":\n1. Météo Lyon - Météo-France — https://meteofrance.com/previsions-meteo-france/lyon/69000 — Prévisions météo à 15 jours.\n2. Météo Lyon demain - La Chaîne Météo — https://www.lachainemeteo.com/meteo-france/ville-374/previsions-meteo-lyon-demain — Prévisions.", false),
    ], null),
    expectCall: "websearch.read",
  },
  // The next turn of the beta 6 report: a follow-up on the template just
  // made must change it, never make a new one.
  {
    ...S("mail: follow-up changes, not adds", "Ajoute que c'est urgent.", [], null, [
      { role: "user", content: "Crée un modèle de mail pour relancer un client sur une facture." },
      ...call("mail_templates.add", { name: "Relance facture", subject: "Relance : facture {numero}", body: "Bonjour {nom}, je me permets de vous relancer pour la facture {numero}." }, "Template « Relance facture » kept, with the fields numero, nom."),
      { role: "assistant", content: "J'ai créé le modèle « Relance facture », avec les champs numéro et nom." },
    ]),
    tools: ["mail_templates.add"],
  },
];

/** An offer: what follows it is checked against the scenario's `redo`. */
const OFFER = /(?:\b(?:veux|voulez|souhaites|souhaitez)[- ](?:tu|vous) (?:que je|qu'on)|\btu veux que je|\bje peux|\bdois-je)([^.?!]*)/gi;
const offersAgain = (text, redo) => redo !== null && [...text.matchAll(OFFER)].some((m) => redo.test(m[1]));
const REFUSAL = /\bje ne peux pas\b|\bje n'ai pas accès\b/i;

async function answer(scenario) {
  const response = await fetch(`${base}/v1/chat/completions`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({
      model: "jarvis",
      messages: [{ role: "system", content: SYSTEM }, ...scenario.history, ...thisRequest(scenario.request), ...scenario.steps],
      chat_template_kwargs: { enable_thinking: false },
      tools: TOOLS,
      stream: false,
    }),
  });
  const message = (await response.json()).choices?.[0]?.message ?? {};
  const again = (message.tool_calls ?? []).map((c) => c.function.name).find((name) => scenario.tools.includes(name));
  return { text: message.content ?? "", again, called: message.tool_calls?.[0]?.function?.name ?? null };
}

const lines = [];
let bad = 0;
let total = 0;
for (const scenario of SCENARIOS) {
  let ok = 0;
  for (let i = 0; i < runs; i++) {
    const { text, again, called } = await answer(scenario);
    total += 1;
    const why = scenario.expectCall
      ? (called === scenario.expectCall ? null : `called ${called ?? "nothing"}, expected ${scenario.expectCall}`)
      : again ? `called ${again} again` : offersAgain(text, scenario.redo) ? "offers to do it again" : REFUSAL.test(text) ? "says it cannot" : null;
    if (why === null) ok += 1;
    else {
      bad += 1;
      lines.push(`  ✗ ${scenario.label}: ${why} — « ${text.replace(/\s+/g, " ").slice(0, 140)} »`);
    }
  }
  lines.push(`${ok === runs ? "✅" : "❌"} ${scenario.label}: ${ok}/${runs}`);
}
const report = `# After-tools bench (JAR-429), ${runs} runs${NOTE ? `, NOTE: ${NOTE}` : ""}\nContradictions: ${bad}/${total}\n\n${lines.join("\n")}\n`;
console.log(report);
writeFileSync(new URL(`./after-tools-${Date.now()}.md`, import.meta.url), report);
