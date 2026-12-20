# S1 tools bench

The bench that measured the language models (ADR-0087): every tool the app
offers, asked for in realistic French requests, against a running
llama-server.

- `dump-tools.mjs <repo>`: starts each built plugin over MCP and writes the
  tools it lists to `tools.json`. Build the plugins first (`cargo build -p
  jarvis-files -p jarvis-office ...`).
- `tools-bench.mjs <base-url> [runs] [prompt-file]`: 101 requests over the 39
  tools (including follow-up requests for JAR-425). A request passes when the first tool called is right, or when none
  is called and none is needed. It prints the overall score, the per-tool
  scores, the failures, leaked action claims without a tool, and the first token's median and 90th percentile, and
  writes them to `tools-bench-<time>.md`.
  - `GUARD=1` asks an answer that claims an action again once with a 32-token
    thinking, as the agent loop does; `REFUSALS=1` asks a « je ne peux pas »
    again too.
  - `DUMP=<file>` writes every first answer with no tool call, one JSON line
    each, so the core's own claim rules (`claims.rs`) can judge them; this
    file's lists are a copy.
  - `DESC=desc.json` overrides tool descriptions; `QUIZ_HINT=1` gives the
    quiz start's real result; `THINKING=1` turns thinking on.
- `deferred-bench.mjs <base-url> <connection.json> <scenarios.json> [runs]
  [prompt-file]`: a connection's tools sent whole (`MODE=whole`) or behind
  `tools.load` and its index (`MODE=deferred`, the default), as the agent
  loop builds them (ADR-0111). `connection.json` is the server's
  `tools/list` result; `linear-scenarios.json` holds requests aimed at
  Linear's tools. A connection request passes when the model calls its tool,
  at once or after loading it; it prints the score, the first token, the time
  to the right call and the prompt's tokens as the server counts them.
- `after-tools-bench.mjs <base-url> [runs] [prompt-file]`: the turn's last
  answer once its tools succeeded (JAR-429). It fails when the answer offers
  to do again what was just done, says it cannot, or calls the same tool
  again; a follow-up on a template just made must change it, not add one.
  `NOTE=<text>` appends a line to each result of a tool that changes
  something, to compare wordings.
- `why.mjs <base-url>`: replays failing requests with thinking on and prints
  the model's reasoning.
- Diagnosis, the tools that found the line of the prompt that kept the
  model from calling tools: `s1.mjs` (tool calls streamed, a closed
  connection, the prompt's tokens), `ablate.mjs` (the prompt without one line
  at a time), `variants.mjs` and `placement.mjs` (wordings of a line and
  where it goes), `answers.mjs` (the plain answers' length and Markdown),
  `budget.mjs` (the per-request thinking budget), `tpl.mjs` (the chat
  template llama-server renders).
- `prompt-*.txt`: the prompts compared; `results/`: the raw outputs of each
  run, whose figures are in ADR-0087.
- `prompt.txt`: the system prompt measured. The core's prompt is in
  `crates/jarvis-core/src/agent/prompt.rs`: keep the two in step.

Start llama-server with the app's arguments, for example:

```sh
llama-server --model <model.gguf> --port 8089 --jinja --ctx-size 32768 \
  --cache-type-k q8_0 --cache-type-v q8_0 --flash-attn on --no-webui
node scripts/s1-bench/dump-tools.mjs .
QUIZ_HINT=1 DESC=scripts/s1-bench/desc.json GUARD=1 REFUSALS=1 \
  node scripts/s1-bench/tools-bench.mjs http://127.0.0.1:8089 3 scripts/s1-bench/prompt.txt
```

The core's tools and prompt are copied here, not read from the code: moving
the bench into `jarvis-bench` so it reads them from the code is JAR-358.
