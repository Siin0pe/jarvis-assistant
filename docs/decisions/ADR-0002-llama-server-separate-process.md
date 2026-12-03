# ADR-0002: llama-server as a separate process

- Status: Accepted
- Date: 2026-12-03
- Tickets: JAR-5

## Context

The local model can be served from inside our process (a Rust binding to llama.cpp, such as `llama-cpp-2`) or by llama.cpp's own HTTP server, `llama-server`.

## Decision

The core starts and supervises `llama-server` as a child process, listening on 127.0.0.1 only, and talks to its OpenAI-compatible API (`/v1/chat/completions`, streamed).

## Consequences

- A model crash does not take the core down: the core restarts the server without losing the session (spec ENF-05).
- The workspace does not compile C++, and llama.cpp updates do not require a Rust binding update.
- The model stays loaded between turns; switching profiles means restarting the server.
- Tool calls use llama-server's Jinja chat template (`--jinja`, on by default).

## Sources

- [llama-server README](https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md): "OpenAI API compatible chat completions"; `--jinja` "(default: enabled)".
- [llama.cpp function calling](https://github.com/ggml-org/llama.cpp/blob/master/docs/function-calling.md).
- Project specification, §6.3.
