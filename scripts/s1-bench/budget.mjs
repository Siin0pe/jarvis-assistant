const base = process.argv[2];
for (const extra of [{}, { reasoning_budget: 8 }, { thinking_budget_tokens: 8 }, { reasoning_budget_tokens: 8 }, { chat_template_kwargs: { enable_thinking: true }, reasoning_effort: "low" }]) {
  const r = await fetch(`${base}/v1/chat/completions`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({
    model: "j", messages: [{ role: "user", content: "Combien font 17 fois 23 ? Explique." }],
    chat_template_kwargs: { enable_thinking: true }, max_tokens: 600, ...extra }) });
  const j = await r.json();
  const m = j.choices?.[0]?.message ?? {};
  console.log(JSON.stringify(extra), "→ reasoning", (m.reasoning_content ?? "").length, "chars", j.error ? JSON.stringify(j.error) : "");
}
