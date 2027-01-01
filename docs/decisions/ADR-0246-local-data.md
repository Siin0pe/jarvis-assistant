# ADR-0246: Local data

## Decision

History and memory in SQLite, settings in TOML edited key by key, secrets in the system's vault. Each finished turn is recorded off the turn's path. Memory can be read, corrected, erased and turned off. A procedure is a memory with a name.

## Why

The data is yours and stays on your computer, in forms that survive an update and can be repaired by hand.

## Safeguards

- No secret in a file or a log.
- Settings are written atomically.
- A memory is context, never an order.
- Keeping a procedure always asks a card, and is refused after outside text.
- A published migration never changes; a new one is added.
- A settings file that cannot be read is never overwritten.
- A journal of changes keeps paths and kinds, never contents.
