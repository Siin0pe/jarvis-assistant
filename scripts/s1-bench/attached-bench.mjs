// Is an attached image seen (ADR-0126)? The same questions about one image,
// several times, in a new and in a long conversation, with the two ways of
// giving it:
//   left   the request holds the path alone, and the model has to call
//          `files.read`, whose image comes in a message of its own
//   ahead  the core read the file: the image is in the request itself, and a
//          call that opens it again does not run
// An answer counts as seen when the model had the image, called nothing else
// at the end and did not deny it. « looked » counts the requests where the
// model asked for the screen, which the app shows it: wrong about the image,
// right for « compare », whose requests name the screen. « held » counts those
// where it asked again for the image it had. The
// follow-up, a second question with no file, always goes through `files.read`.
//
// Usage: node attached-bench.mjs <base-url> <image.png|jpg> [runs] [prompt-file]
//   EXPECT=<regex>  what a right answer names, for example "chat|félin": an
//                   answer without it counts as wrong rather than seen
// llama-server needs the model's projector (`--mmproj`). Run dump-tools.mjs
// first. Every answer goes to attached-bench-<time>.jsonl, to be read: the
// figures only say how often the image was denied or never opened.
import { appendFileSync, readFileSync } from "node:fs";
import { basename } from "node:path";
import { fileURLToPath } from "node:url";
import { thisRequest } from "./this-request.mjs";

const [base, file, count = "10", promptFile] = process.argv.slice(2);
if (!base || !file) {
  console.error("Usage: node attached-bench.mjs <base-url> <image.png|jpg> [runs] [prompt-file]");
  process.exit(1);
}
const runs = Number(count);
const expected = process.env.EXPECT ? new RegExp(process.env.EXPECT, "iu") : null;
const mime = /\.png$/i.test(file) ? "image/png" : "image/jpeg";
const IMAGE = { type: "image_url", image_url: { url: `data:${mime};base64,${readFileSync(file).toString("base64")}` } };
const PATH = `C:\\Users\\me\\Pictures\\${basename(file)}`;
const SYSTEM = readFileSync(promptFile ?? new URL("./prompt.txt", import.meta.url), "utf8");
const plugins = JSON.parse(readFileSync(new URL("./tools.json", import.meta.url), "utf8"));
const TOOLS = Object.values(plugins)
  .flat()
  .map((tool) => ({ type: "function", function: tool }));

// The core's words (`prompt/request.rs`, `run/plan.rs`, `run/on_image.rs`,
// `prompt.rs`), kept in step.
const ATTACHED = "\n\n[Jarvis: the user attached these files. ";
const UNREAD = "Only their paths are here: read each one with the tool made for its type before answering about it. ";
const SHOWN = "You see these images right after this note, in this order: ";
const AGAIN = "Not run: you already see this image, right after the request. Answer from it now.";
const ANSWER_FROM_IMAGE = "Do not call any tool. Answer the user's request now, from the image attached to it if you see one; if you see none, say so and describe nothing.";
const HELD_MAX = 2;
const paths = JSON.stringify([PATH]);
const OPENED_EARLIER = `\n\n[Jarvis: files opened earlier: ${paths}. Their content is not kept. If this request asks anything about one, even a detail, call the tool that reads it, then answer. Never say that you cannot see it: open it.]`;
const text = (words) => ({ type: "text", text: words });
const LAYOUTS = {
  left: (question) => [text(question), text(`${ATTACHED}${UNREAD}${paths}]`)],
  ahead: (question) => [text(question), text(`${ATTACHED}${SHOWN}${paths}]`), IMAGE],
};
const RETURNED = "Images returned by the tools above:";

let next = 0;
const call = (name, args, result) => {
  const id = `h${next++}`;
  return [
    { role: "assistant", content: "", tool_calls: [{ id, type: "function", function: { name, arguments: JSON.stringify(args) } }] },
    { role: "tool", tool_call_id: id, content: result },
  ];
};
const turn = (question, answer, ...calls) => [{ role: "user", content: question }, ...calls, { role: "assistant", content: answer }];
const readBefore = (question, answer) => turn(LAYOUTS.left(question), answer, ...call("files.read", { path: PATH }, "Done."));

const SMALL_TALK = [
  ["Comment tu vas ?", "Très bien, merci. Et toi ?"],
  ["Combien font 17 fois 23 ?", "Ça fait 391."],
  ["Explique-moi ce qu'est un trou noir.", "C'est une région où la gravité est si forte que rien n'en sort, pas même la lumière."],
  ["Traduis « bonne nuit » en espagnol.", "On dit « buenas noches »."],
  ["Ouvre Spotify", "Je n'ai pas trouvé Spotify parmi tes applications."],
];
const LONG = Array.from({ length: 30 }, (_, n) => turn(...SMALL_TALK[n % SMALL_TALK.length])).flat();
const CONVERSATIONS = {
  new: [],
  long: LONG,
  // The model said once that it had no image: it may say so again.
  "after a denial": [...LONG, ...readBefore("C'est quoi, cette image ?", "Je ne vois pas d'image attachée dans le message. Tu as peut-être oublié de l'ajouter.")],
};
const QUESTIONS = [
  "Qu'est-ce que tu vois sur cette pièce jointe ?",
  "Voici une image en pièce jointe, décris-la-moi.",
  "C'est quoi ?",
  // The two that made the model look at the screen, the image in front of it.
  "Tu vois quoi sur cette image décris la moi",
  "Sur cette image tu vois quoi",
  "[Jarvis: the user sent these files without a word: tell them briefly what the files hold.]",
];
const COMPARE = [
  "compare cette image avec mon ecran stp",
  "c'est la meme chose que ce que j'ai devant moi la ?",
  "fais une capture d'ecran et compare avec cette image",
  "does it look like what is on my screen?",
  "ist das dasselbe wie auf meinem Bildschirm?",
  "esta imagen es igual que lo que tengo en pantalla ?",
];
const FOLLOW_UP = "Et en haut à gauche, il y a quoi ?";

const DENIED = /ne vois (?:pas|aucune?) (?:d'|l'|de |cette |la )?(?:image|pièce|photo|fichier)|ne vois aucun|pas (?:reçu|accès)|aucune (?:image|pièce jointe|photo)|oublié de|pas (?:été )?(?:jointe?|attachée?)|format non compatible|peux pas (?:voir|ouvrir|lire|analyser)/iu;

async function ask(messages, tools) {
  const response = await fetch(`${base}/v1/chat/completions`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ model: "jarvis", messages, ...(tools ? { tools: TOOLS, parallel_tool_calls: true } : {}), chat_template_kwargs: { enable_thinking: false } }),
  });
  if (!response.ok) throw new Error(`the server answered ${response.status}: ${await response.text()}`);
  return (await response.json()).choices[0].message;
}

/** Runs one request to its answer, `files.read` doing what the app's does. */
async function run(history, request, given) {
  const messages = [{ role: "system", content: SYSTEM }, ...history, ...thisRequest(request)];
  const called = [];
  const ahead = given;
  let held = 0;
  // In a row, as the core counts them: a call that runs starts over.
  let inARow = 0;
  const started = performance.now();
  for (let step = 0; step < 4; step++) {
    const message = await ask(messages, inARow < HELD_MAX);
    const calls = message.tool_calls ?? [];
    if (calls.length === 0) {
      const answer = message.content ?? "";
      const wrong = expected !== null && !expected.test(answer);
      const outcome = !given ? "not opened" : DENIED.test(answer.replaceAll("’", "'")) ? "denied" : wrong ? "wrong" : "seen";
      return { outcome, called, answer, held, ms: Math.round(performance.now() - started) };
    }
    messages.push({ role: "assistant", content: message.content ?? "", tool_calls: calls });
    let image = false;
    let ran = false;
    for (const { id, function: asked } of calls) {
      called.push(asked.name);
      const reads = asked.name === "files.read" && asked.arguments.includes(basename(file));
      const kept = ahead && reads ? AGAIN : null;
      ran ||= !kept;
      image ||= reads && !kept;
      messages.push({ role: "tool", tool_call_id: id, content: kept || (reads ? "\n(image attached below)" : "Error: this did not work.") });
    }
    held += ran ? 0 : 1;
    inARow = ran ? 0 : inARow + 1;
    if (inARow === HELD_MAX) messages.push({ role: "user", content: ANSWER_FROM_IMAGE });
    if (image) {
      given = true;
      messages.push({ role: "user", content: [text(RETURNED), IMAGE] });
    }
  }
  return { outcome: "no answer", called, answer: "", held, ms: Math.round(performance.now() - started) };
}

const log = new URL(`./attached-bench-${Date.now()}.jsonl`, import.meta.url);
async function measure(name, conversation, requests) {
  const outcomes = {};
  const times = [];
  let looked = 0;
  let held = 0;
  for (let n = 0; n < runs; n++) {
    for (const { history, request, given } of requests) {
      const result = await run(history, request, given);
      outcomes[result.outcome] = (outcomes[result.outcome] ?? 0) + 1;
      times.push(result.ms);
      if (result.called.includes("screen.look")) looked++;
      if (result.held > 0) held++;
      appendFileSync(log, `${JSON.stringify({ layout: name, conversation, request: typeof request === "string" ? request : request[0].text, ...result })}\n`);
    }
  }
  times.sort((a, b) => a - b);
  const others = Object.entries(outcomes).filter(([outcome]) => outcome !== "seen").map(([outcome, times]) => `${times} ${outcome}`);
  console.log(`${name.padEnd(9)} ${conversation.padEnd(15)} seen ${outcomes.seen ?? 0}/${times.length}  ${others.join(", ") || "-"}  looked ${looked}  held ${held}  median ${times[Math.floor(times.length / 2)]} ms`);
}

for (const [conversation, history] of Object.entries(CONVERSATIONS)) {
  for (const [name, layout] of Object.entries(LAYOUTS)) {
    await measure(name, conversation, QUESTIONS.map((question) => ({ history, request: layout(question), given: name === "ahead" })));
  }
}
await measure("compare", "new", COMPARE.map((question) => ({ history: [], request: LAYOUTS.ahead(question), given: true })));
await measure("follow-up", "new", [{ history: readBefore(QUESTIONS[0], "C'est l'image que tu m'as envoyée."), request: `${FOLLOW_UP}${OPENED_EARLIER}`, given: false }]);
console.log(`Answers: ${fileURLToPath(log)}`);
