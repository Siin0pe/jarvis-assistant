# AGENTS.md: crates/jarvis-model/

Rules for work on the model server: llama-server, its requests and its health. The root [AGENTS.md](../../AGENTS.md) and the theme files of [docs/rules/](../../docs/rules/README.md) apply as well. A rule is added here in the same change that fixes the mistake ([how](../../docs/rules/README.md#adding-a-rule)).

- **llama-server sends a speed of 0 for the first token** (`n_gen_tps` of `server-common.h`: the first token comes with the prompt, so no step is timed): 0 is « not measured », never shown (JAR-195). And a load read as a difference of two readings (`sysinfo`'s CPU) covers the whole pause on its first value: the telemetry drops the first one of each feed.
