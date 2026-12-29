---
name: review-before-showing
description: The review an agent runs on its own change before it shows, commits or pushes it in this repository - architecture first (dependencies, ports and adapters, one responsibility per file, imports, DDD, enums), then the clones it adds and the Rust Book checklist, other systems' code, copies kept in step, personal data, the open pull requests and the ticket. Use it after every change, before the message that presents it, without being asked.
---

# Review before showing

The rules are in [docs/rules/agent-work.md](../../../docs/rules/agent-work.md), [docs/rules/code.md](../../../docs/rules/code.md) and the root [AGENTS.md](../../../AGENTS.md); this skill is the order to apply them in. Run every step; say which one could not run, never that it passed.

1. **The diff, read whole.** `git diff main...HEAD` plus the working tree. Nothing in it you cannot explain.
2. **Architecture**, before any detail, against [code.md](../../../docs/rules/code.md) (« Module layout », « Design rules ») and the root [AGENTS.md](../../../AGENTS.md) checklist:
   - **dependencies**: the edges `check-crate-graph.mjs` allows; `jarvis-core` depends on `jarvis-protocol` only; a port takes the contract's types, never an implementation's;
   - **one responsibility per file**: split by domain role and by dependency (`check-crate-responsibilities.mjs`);
   - **imports**: no cycle (`check-module-cycles.mjs` and the child's `use` lines);
   - **DDD**: names from the specification; a value of the domain has its own type; a rule lives with the data it protects; one part reaches another only through a port, a command or an event;
   - **enums**: several `bool`s that describe one state are an enum; an outcome a caller must check next is the return type; a `match` on the domain's enums has no catch-all.
3. **Ownership**, as [code.md](../../../docs/rules/code.md) states it (« Borrow, or take the value and move it; clone only where the owner keeps its copy »): list every `.clone()`, `.to_owned()`, `.to_string()`, `.to_vec()`, `collect()` the diff adds outside tests; justify or remove each.
4. **The rest of the Rust Book.** Walk [the checklist](../rust-book-review/SKILL.md).
5. **Other systems.** Search `linux.rs`, `unix.rs`, `other.rs`, `macos.rs` and every `#[cfg(not(windows))]` block for what the diff renamed or changed.
6. **Copies in step.** [agent-work.md](../../../docs/rules/agent-work.md), « Keep a copy in step with what it copies, in the same change ».
7. **Personal data.** Grep the diff, the commit message, the pull request text and any ticket text for a name, a username, an e-mail address, a local path with a username, the user's own requests or history.
8. **The checks.** The root [AGENTS.md](../../../AGENTS.md) « Commands » and « Checks are never bypassed ». Each fix has a named test that a mutation of the fix makes fail ([tests.md](../../../docs/rules/tests.md)).
9. **Around the change.** The open pull requests: files in common and a simulated merge ([agent-work.md](../../../docs/rules/agent-work.md), « Before a ticket »). The ticket: status moved, `Fixes` or `Refs`.
10. **The message.** What changed, what it costs, what was not run or not measured, one recommendation.
