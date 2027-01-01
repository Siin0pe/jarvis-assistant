# ADR-0235: Core and adapters

## Decision

The core is in Rust and holds only rules. It reads no file, clock, network or system name: one trait per need, one adapter per trait, all wired by the application. A required service that is missing is named and stops the start, never faked. An optional one is off with an honest stand-in.

What the model writes only chooses among what the system lists: nothing it writes is executed as it is.

## Why

Rules that reach nothing can be tested with fakes and stay the same on every system. A faked service would report work that never happened.

## Safeguards

- The core depends on the protocol crate only; CI checks the dependency graph and what each module may name.
- Only the application creates adapters.
- A child process dies with its whole tree when Jarvis dies, on the systems that guarantee it.
- A program is chosen by its whole listed name; no free command is ever run.
