---
name: review-before-showing
description: The review an agent runs on its own change before it shows, commits or pushes it in this repository - architecture first (dependencies, ports and adapters, one responsibility per file, imports, DDD, enums), then the clones it adds and the Rust Book checklist, other systems' code, copies kept in step, personal data, the open pull requests and the ticket. Use it after every change, before the message that presents it, without being asked.
---

# Review before showing

The rules are in [docs/rules/agent-work.md](../../../docs/rules/agent-work.md) and [docs/rules/code.md](../../../docs/rules/code.md); this skill is the order to apply them in. Run every step; say which one could not run, never that it passed.

1. **The diff, read whole.** `git diff main...HEAD` plus the working tree. Nothing in it you cannot explain.
2. **Architecture**, before any detail, against the root [AGENTS.md](../../../AGENTS.md) checklist (« Ports and adapters », « DDD ») and [code.md](../../../docs/rules/code.md) (« Module layout », « Design rules »):
   - **dependencies**: `jarvis-core` depends on `jarvis-protocol` only; a need of the core is a trait in the protocol, implemented by an adapter crate and wired in the shell; a port takes the contract's types, never an implementation's; no new edge between workspace crates beyond what `check-crate-graph.mjs` allows;
   - **one responsibility per file**: split by domain role, never one type per file, and by dependency too (data in, data out, leaves import nothing; the outside crate stays in the module that owns it, `check-crate-responsibilities.mjs`); 800 lines at most;
   - **imports**: no cycle, the hidden one included: a child imports nothing of its parent but the type its own `impl` blocks extend, and the vocabulary two modules share goes in a leaf both import (`check-module-cycles.mjs` does not see a child's import of a parent that calls it by path: read the child's `use` lines);
   - **DDD**: names from the specification's language; a value of the domain has its own type, never a bare string or number; a rule lives with the data it protects; one part reaches another only through a port, a command or an event;
   - **enums**: several `bool`s that describe one state are an enum; an outcome a caller must check next is the return type; a `match` on the domain's enums has no catch-all.
3. **Ownership.** List every `.clone()`, `.to_owned()`, `.to_string()`, `.to_vec()`, `collect()` the diff adds outside tests. For each: does the owner keep its copy? If not, borrow, or take the value and move it (`std::mem::take` on a field the caller is done with). A clone that stays gets a one-line reason.
4. **The rest of the Rust Book.** Walk [the checklist](../rust-book-review/SKILL.md): structs rather than tuples with a `bool`, an enum where flags describe one state, `Result` and `?`, `let … else`, iterators where they simplify. Parse into the type the deciding code keeps, rather than validating and keeping the text.
5. **Other systems.** Search `linux.rs`, `unix.rs`, `other.rs`, `macos.rs` and every `#[cfg(not(windows))]` block for what the diff renamed or changed.
6. **Copies in step.** Protocol type changed: bindings regenerated (`cargo nextest run -p jarvis-protocol`) and in the diff. System prompt or claim lists changed: the bench's copies (`scripts/s1-bench/`) changed with them.
7. **Personal data.** Grep the diff, the commit message, the pull request text and any ticket text for a name, a username, an e-mail address, a local path with a username, the user's own requests or history.
8. **The checks.** The commands of the root [AGENTS.md](../../../AGENTS.md) (`npm run ci` runs them all). Each fix has a named test that a mutation of the fix makes fail.
9. **Around the change.** The open pull requests: files in common and a simulated merge. The ticket: status moved, `Fixes` or `Refs`.
10. **The message.** What changed, what it costs, what was not run or not measured, one recommendation.
