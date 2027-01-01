# ADR-0242: Model engine

## Decision

The model runs in llama-server, a child process on 127.0.0.1, at a pinned version. Jarvis starts it, watches it and restarts it a limited number of times. Model and vision run on the graphics card, the overflow in memory. CUDA and Vulkan ship together. The context size is automatic or chosen. A few slots share one cache, so a short request can judge a sentence heard during a turn.

## Why

A separate process survives a crash of the engine and lets it be replaced without rebuilding Jarvis.

## Safeguards

- A new random key at each start, never on a command line or in a log.
- llama-server dies with Jarvis on Windows and Linux; not guaranteed on macOS after a crash.
- The log receives only lines from a closed list; its error line is shown, never logged.
- A short request that fails or cannot be read leaves the turn running.
