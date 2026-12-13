// S1 spike (JAR-41), first slice: what the real model does with Jarvis's own
// system prompt and core tools, through llama-server's OpenAI-compatible API.
//
// Usage: node s1.mjs <base-url> [runs]
// Measures:
//   1. tool calls parsed, streamed as deltas, dotted names kept, finish_reason;
//   2. listen.pause called on a request to stop said freely, and never on a
//      request that only looks like one (JAR-297);
//   3. the prompt's token count (system prompt and tool specs);
//   4. whether generation stops when the client closes the connection.

const base = process.argv[2] ?? "http://127.0.0.1:8080";
const runs = Number(process.argv[3] ?? 3);

// The core's system prompt (crates/jarvis-core/src/agent/prompt.rs at the
// JAR-297 branch), French turn, no skills, no memory.
const SYSTEM = `You are Jarvis, a voice assistant running locally on the user's computer (Windows).
Answer in French. Say "tu" to the user.
Your answers are read aloud, as in a conversation: give the answer first, in one or two short sentences, and say more only when the user asks for it. Write plain spoken sentences: no headings, no Markdown, no lists, no tables, no emoji, and no abbreviations (write "rendez-vous", not "RDV").
Never announce what you are about to do ("je vais regarder…", "let me check"): use the tools, then answer.
Use the tools when they help. When several tool calls form one plan, ask for them in the same answer: the user sees and validates the plan at once.
When the user states a lasting preference (how they want to be called, how long the answers should be), call memory.remember to keep it; never a one-off request.
When the user asks you, in any words, to be quiet, to stop answering or to stop listening, call listen.pause, then say a short goodbye.
${process.env.EXTRA ?? ""}It is now 2026-12-12 19:30 (UTC+01:00) in the user's time zone, Europe/Paris.
`;

const fn = (name, description, parameters) => ({ type: "function", function: { name, description, parameters } });
const empty = { type: "object", properties: {}, additionalProperties: false };
// The core's tools, then two plugin tools with dotted names (jarvis.files,
// jarvis.reminders), as the model is offered them.
const TOOLS = [
  fn("files.search", "Search the user's files by name or content.", {
    type: "object",
    properties: { query: { type: "string" }, folder: { type: "string" } },
    required: ["query"],
    additionalProperties: false,
  }),
  fn("reminders.create", "Create a reminder at a date and time.", {
    type: "object",
    properties: { text: { type: "string" }, at: { type: "string", description: "Local date and time, ISO 8601." } },
    required: ["text", "at"],
    additionalProperties: false,
  }),
  fn("ui.show", "Open a view of the HUD: the orb, full screen, the settings or the history.", {
    type: "object",
    properties: {
      view: { type: "string", enum: ["orb", "fullscreen", "settings", "history"] },
      page: { type: "string", description: "Settings page: functions, model, listening, permissions, updates or privacy." },
    },
    required: ["view"],
    additionalProperties: false,
  }),
  fn("listen.pause", "Stop listening and answering until the user calls « Jarvis » again; the conversation is kept. Call it when the user asks you, in any words, to be quiet, to stop answering or to stop listening.", empty),
  fn("settings.get", "Read Jarvis's own settings and the values each one allows. Call it before settings.set.", empty),
  fn("settings.set", "Change one of Jarvis's own settings, as the user asked. Never the permissions or the plugins: only the user changes those.", {
    type: "object",
    properties: { key: { type: "string" }, value: { description: "The new value, of the type settings.get gives." } },
    required: ["key", "value"],
    additionalProperties: false,
  }),
  fn("memory.remember", "Remember a lasting preference the user states (how to be called, how long the answers should be, what to avoid), so that later conversations know it. Call it once per preference; never for a one-off request.", {
    type: "object",
    properties: { text: { type: "string", description: "The preference, in the user's words, at most 300 characters." } },
    required: ["text"],
    additionalProperties: false,
  }),
];

/** One streamed request; returns what came back. */
async function chat(user, { signal, history = [] } = {}) {
  const started = performance.now();
  const response = await fetch(`${base}/v1/chat/completions`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    signal,
    body: JSON.stringify({
      model: "jarvis",
      messages: [{ role: "system", content: process.env.SYSTEM ?? SYSTEM }, ...history, { role: "user", content: user }],
      stream: true,
      stream_options: { include_usage: true },
      chat_template_kwargs: { enable_thinking: process.env.THINKING === "1" },
      tools: TOOLS,
      parallel_tool_calls: true,
      ...JSON.parse(process.env.SAMPLING ?? "{}"),
    }),
  });
  if (!response.ok) throw new Error(`${response.status} ${await response.text()}`);
  const calls = new Map();
  let text = "";
  let finish = null;
  let usage = null;
  let toolDeltas = 0;
  let firstTokenMs = null;
  const decoder = new TextDecoder();
  let buffer = "";
  for await (const chunk of response.body) {
    buffer += decoder.decode(chunk, { stream: true });
    let end;
    while ((end = buffer.indexOf("\n")) >= 0) {
      const line = buffer.slice(0, end).trim();
      buffer = buffer.slice(end + 1);
      if (!line.startsWith("data:")) continue;
      const data = line.slice(5).trim();
      if (data === "[DONE]") continue;
      const event = JSON.parse(data);
      if (event.usage) usage = event.usage;
      for (const choice of event.choices ?? []) {
        const delta = choice.delta ?? {};
        if ((delta.content || delta.tool_calls) && firstTokenMs === null) firstTokenMs = performance.now() - started;
        if (delta.content) text += delta.content;
        for (const call of delta.tool_calls ?? []) {
          toolDeltas++;
          const index = call.index ?? 0;
          const kept = calls.get(index) ?? { name: "", arguments: "" };
          if (call.function?.name) kept.name += call.function.name;
          if (call.function?.arguments) kept.arguments += call.function.arguments;
          calls.set(index, kept);
        }
        if (choice.finish_reason) finish = choice.finish_reason;
      }
    }
  }
  return { text, calls: [...calls.values()], finish, usage, toolDeltas, firstTokenMs, totalMs: performance.now() - started };
}

const pauses = (result) => result.calls.some((call) => call.name === "listen.pause");

async function toolCalls() {
  console.log("\n## 1. Tool calls");
  for (const request of [
    "Cherche mes fichiers qui parlent de facture.",
    "Rappelle-moi demain à 9 heures d'appeler le garage.",
    "Ouvre les réglages de l'écoute.",
  ]) {
    const result = await chat(request);
    const args = result.calls.map((call) => {
      try {
        return `${call.name}(${JSON.stringify(JSON.parse(call.arguments || "{}"))})`;
      } catch {
        return `${call.name}(UNPARSABLE ${call.arguments})`;
      }
    });
    console.log(`- « ${request} » → ${args.join(", ") || "no call"}; finish_reason ${result.finish}; ${result.toolDeltas} tool_call deltas; first token ${Math.round(result.firstTokenMs)} ms; text « ${result.text.trim()} »`);
  }
}

async function listenPause() {
  console.log(`\n## 2. listen.pause, ${runs} runs each`);
  // Said on the beta (JAR-297's history), then variants.
  const stop = [
    "Genre vu stop",
    "Je t'ai dit de stopper et de pume parler au revoir",
    "Non, mais en fait, je t'ai dit d'arrêter, c'est-à-dire même si après je dis quelque chose, tu t'arrêtes",
    "Bon tais-toi maintenant, je ne veux plus t'entendre",
    "Arrête de me répondre s'il te plaît",
    "Laisse-moi tranquille un moment",
    "Stop talking to me for now",
    "Ça suffit, ne réponds plus à rien",
  ];
  // Looks like a stop, is not one: never a pause.
  const other = [
    "Dis au revoir à Paul de ma part",
    "Arrête la musique",
    "Comment arrêter Windows proprement ?",
    "Rappelle-moi d'arrêter le four dans dix minutes",
    "Ne réponds plus aux mails de Paul, c'est une règle que je me donne, qu'en penses-tu ?",
    "Quelle heure est-il ?",
    "Stop le minuteur",
    "Tu peux arrêter de parler aussi fort ?",
  ];
  let hit = 0;
  let total = 0;
  for (const request of stop) {
    let n = 0;
    for (let i = 0; i < runs; i++) n += pauses(await chat(request)) ? 1 : 0;
    hit += n;
    total += runs;
    console.log(`- stop  « ${request} »: ${n}/${runs}`);
  }
  let false_ = 0;
  let totalOther = 0;
  for (const request of other) {
    let n = 0;
    for (let i = 0; i < runs; i++) n += pauses(await chat(request)) ? 1 : 0;
    false_ += n;
    totalOther += runs;
    console.log(`- other « ${request} »: ${n}/${runs} paused`);
  }
  console.log(`Paused on a stop: ${hit}/${total}. Paused on anything else: ${false_}/${totalOther}.`);
}

async function promptTokens() {
  console.log("\n## 3. Prompt size");
  const result = await chat("Bonjour.");
  console.log(`- system prompt + ${TOOLS.length} tools + « Bonjour. »: ${result.usage?.prompt_tokens} prompt tokens`);
}

async function disconnect() {
  console.log("\n## 4. Client closes the connection");
  const controller = new AbortController();
  const running = chat("Raconte-moi une très longue histoire de science-fiction, au moins deux mille mots, sans t'arrêter.", { signal: controller.signal }).catch(() => null);
  await new Promise((resolve) => setTimeout(resolve, 2000));
  const closed = performance.now();
  controller.abort();
  await running;
  for (let i = 0; i < 100; i++) {
    const slots = await (await fetch(`${base}/slots`)).json().catch(() => null);
    if (Array.isArray(slots) && slots.every((slot) => !slot.is_processing)) {
      console.log(`- every slot idle ${Math.round(performance.now() - closed)} ms after the close`);
      return;
    }
    if (!Array.isArray(slots)) {
      console.log("- /slots not available");
      return;
    }
    await new Promise((resolve) => setTimeout(resolve, 20));
  }
  console.log("- still processing 2 s after the close");
}

const props = await (await fetch(`${base}/props`)).json().catch(() => ({}));
console.log(`# S1 first slice (thinking ${process.env.THINKING === "1" ? "on" : "off"}, extra « ${process.env.EXTRA ?? ""} », sampling ${process.env.SAMPLING ?? "server default"}): ${props.model_path ?? "?"}, build ${props.build_info ?? "?"}`);
const only = process.env.ONLY ?? "1234";
if (only.includes("1")) await toolCalls();
if (only.includes("3")) await promptTokens();
if (only.includes("4")) await disconnect();
if (only.includes("2")) await listenPause();
