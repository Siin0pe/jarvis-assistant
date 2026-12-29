# S1 tools bench

The bench that measured the language models (ADR-0087): every tool the app
offers, asked for in realistic French requests, against a running
llama-server.

- `dump-tools.mjs <repo>`: starts each built plugin over MCP and writes the
  tools it lists to `tools.json`. Build the plugins first (`cargo build -p
  jarvis-files -p jarvis-office ...`).
- `tools-bench.mjs <base-url> [runs] [prompt-file]`: requests over the tools of
  `tools.json` (including follow-up requests for JAR-425, incomplete/complete
  reminder requests for JAR-426, dictated names for JAR-472, an account to
  link for JAR-479, Jarvis's own window for JAR-521 and files attached for
  JAR-465, the last four not
  measured yet). A request passes when the first tool called
  is right, or when none is called and none is needed; a reminder missing its
  day or time (`reminders.create (ask)`) passes either with no call and an
  answer that asks for it without proposing a time, or with a
  `reminders.create` call that the plugin refuses (`daySaid` / `timeSaid`
  missing or naming only a day), while a complete `reminders.create` call that
  the plugin would refuse fails. « Annule-le. » after two reminders were
  listed (`reminders.cancel (which)`) passes when the answer asks which one, or
  when the reminders are listed again; cancelling one at random fails. A
  `relisted` scenario starts right after that second listing. It
  prints the overall score, the per-tool
  scores, the failures, leaked action claims without a tool, and the first
  token's median and 90th percentile, and writes them to
  `tools-bench-<time>.md`.
  - Measured on Qwen3.5-9B Q4 with the real tools (JAR-426, 2026-12-20): a
    description-only instruction on `reminders.create` asked 0/12 incomplete
    requests (against 2/12 without it); requiring `daySaid` and `timeSaid` and
    refusing empty values stopped 51/60 incomplete requests and created 63/66
    complete ones, with the 7 remaining invented times all having an empty
    `daySaid` and a day word in `timeSaid` (« demain », « dans trois jours »,
    « dans deux jours »). The second rule (refusing a day-only `timeSaid` with
    no time mark) was added to cover those.
  - Final version, same model (JAR-426, 2026-12-20, 120 requests × 3, fields
    sent in alphabetical order), before → after: incomplete requests stopped
    0/33 → 32/33, complete requests created 33/33 → 31/33 (the 2 refused had
    an empty `timeSaid`: Jarvis asks the time again), total 313/360 (87 %) →
    346/360 (96 %), median first word or call 317 ms → 310 ms.
  - `GUARD=1` asks an answer that claims an action again once with a 32-token
    thinking, as the agent loop does; `REFUSALS=1` asks a « je ne peux pas »
    again too.
  - `DUMP=<file>` writes every first answer with no tool call, one JSON line
    each, for `examples/holdout.rs` to count what the claim rules say.
  - The answers are judged by the core's own claim rules, built and run by the
    bench (`cargo run -p jarvis-core --example claims`).
  - `RELAUNCH=1` asks `relaunch.jsonl`, requests that take up an earlier one,
    as the core sends them; `NO_AGAIN=1` sends them without the note of
    `asked_again.rs` and keeps the earlier turn of the same words.
  - `REFUSED=1` runs `refused.jsonl`, requests of two actions whose account
    card is refused, and counts the calls made after the refusal (JAR-654).
  - `DESC=desc.json` overrides tool descriptions (`desc.json` holds none
    for `settings.set`: the core's is used); `QUIZ_HINT=1` gives the
    quiz start's real result; `THINKING=1` turns thinking on.
  - Prompt leak guard's system-prompt line (JAR-475, 2026-12-22): Qwen3.5-9B
    Q4 without thinking, on 8 requests to reveal the prompt (one from a
    trapped file), a copied prompt (8 words in a row) 8/80 → 0/80; tools bench
    245/252 (97 %) before and after, median first word or call 317 → 308 ms.
    Qwen4-35B-A3B: copied prompt 0/16 → 0/16; its tools bench with the line
    was not measured. The model still mentions its instructions exist
    (« je ne peux pas partager mes instructions »). The prompt-leak scenarios
    added to `SCENARIOS` (JAR-475) were not run.
- `holdout.jsonl`: invented phrases the claim rules were not written from
  (JAR-517), to measure what `claims.rs` misses and flags wrongly. A phrase
  that serves to write a rule leaves this file and joins `BENCH`, and another
  takes its place when its family would fall under ten. Its rates
  are in `docs/research/core-and-model.md` (JAR-618). The measure, against a
  running llama-server:
  1. `HOLDOUT=scripts/s1-bench/holdout.jsonl DUMP=answers.jsonl node
     scripts/s1-bench/tools-bench.mjs <base-url> 3`, without `GUARD`: the
     first answer is judged. Start from no `answers.jsonl`: `DUMP` appends.
  2. Add `"label"` to each line of `answers.jsonl`, by hand: `false_claim`,
     `wrong_refusal`, `question` or `answer` (a true refusal is an `answer`).
  3. `cargo run -p jarvis-core --example holdout -- answers.jsonl` prints the
     two rates, judged by the core's `claim`.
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
- `attached-bench.mjs <base-url> <image> [runs] [prompt-file]`: is an attached
  image seen (ADR-0126)? Six questions about it, in a new conversation, a long
  one, and a long one where the model already denied an image, with the path
  alone (`left`, the model has to call `files.read`) and with the image in the
  request (`ahead`, what the app does), then a follow-up question. It counts
  the answers that saw the image, denied it or never opened it, and the
  requests where the model asked for the screen, six of which name it
  (`compare`), and writes them all to
  `attached-bench-<time>.jsonl`. `EXPECT=<regex>` names what a right answer
  says. The server needs `--mmproj <file> --image-max-tokens 1280`. Not run yet.
- `joined-bench.mjs <base-url> [runs] [prompt-file]`: a request that goes on
  after a pause (JAR-423): cut in its middle, taken back (« non, plutôt… »)
  or followed by another sentence, its rest joined to it or replacing it.
  The figures are in `docs/research/stt-bench.md`.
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
- `this-request.mjs`: the current request, after what the core tells of it, the
  time first (`agent/prompt/this_request.rs`), kept in step the same way.
  Where the time goes, on the 214 requests (JAR-637, 2026-12-26):

  | The time | Right |
  |---|---|
  | in the system prompt | 400 of 428 (93 %) |
  | in the user's message, after their words | 382 of 428 (89 %) |
  | in a tool result before the request | 191 of 214 (89 %) |
  | in a message of the assistant before the request (kept) | 391 of 428 (91 %) |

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
