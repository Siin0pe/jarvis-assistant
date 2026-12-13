const base = process.argv[2];
for (const thinking of [false, true]) {
  const r = await fetch(`${base}/apply-template`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({
    messages: [{ role: "system", content: "SYS" }, { role: "user", content: "Ouvre les réglages." }],
    tools: [{ type: "function", function: { name: "ui.show", description: "Open a view.", parameters: { type: "object", properties: { view: { type: "string" } } } } }],
    chat_template_kwargs: { enable_thinking: thinking },
  }) });
  const j = await r.json();
  console.log(`===== thinking ${thinking}\n${j.prompt}`);
}
