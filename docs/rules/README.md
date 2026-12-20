# Rules of the agent files

The rules every contributor and agent follows are split by where they apply, so a session reads the short root and opens only the files of the zone and the themes it touches ([ADR-0075](../decisions/ADR-0075-agent-files-by-zone.md)).

| File | Holds |
|---|---|
| [AGENTS.md](../../AGENTS.md) | the root: checks that are never bypassed, commands, checklist, git workflow, and the index of the files below. Under 200 lines. |
| [agent-work.md](agent-work.md) | how an agent works: the ticket and the open pull requests first, a change explained first, every proposal with its costs, its own diff reviewed before it is shown, no personal data outside |
| [code.md](code.md) | code rules, module layout and design rules |
| [concurrency.md](concurrency.md) | locks, queues, tasks, spans, cancellation |
| [tests.md](tests.md) | how a test proves something |
| [security.md](security.md) | checks that fail closed, paths, permissions, untrusted input |
| [data-and-config.md](data-and-config.md) | stored values, defaults, files the user edits |
| [build-and-docs.md](build-and-docs.md) | CI, lints, dependencies, documentation, git, proofs of a move |
| [numbers.md](numbers.md) | the numbers of the specification and the reference machine |
| [references.md](references.md) | official references |
| `crates/<crate>/AGENTS.md`, `plugins/AGENTS.md` | the rules of one zone, with a `CLAUDE.md` that imports them |

A rule is written once. `node .github/scripts/check-agent-docs.mjs` (in the local CI and the CI) fails when the root passes 200 lines, when a folder's `AGENTS.md` has no `CLAUDE.md` beside it, when a rule title appears twice, or when a link or a reference to a heading or a rule by its title points at nothing.

## Adding a rule

A lesson a tool can enforce becomes a type, a lint or a check first. Otherwise, add it to the file where someone about to make the mistake would be reading:

1. **One zone** (a crate or the plugins): that zone's `AGENTS.md`.
2. **Several zones, or no zone**: the theme file, chosen by what the rule protects (a lock → `concurrency.md`; a test → `tests.md`; untrusted input → `security.md`; a stored value → `data-and-config.md`; CI, a lint, a dependency, a doc → `build-and-docs.md`; code layout → `code.md`; a value → `numbers.md`).
3. The line is `- **What to do**: how the code does it and why`, in the present tense, naming the type, function, check or test that holds it. No incident, no ticket number, no date: those belong in the commit and the pull request. When a rule of the same family exists, merge into it: keep the general rule and the mechanisms in force, not the cases that produced them.
4. Search the files for the rule before you write it: `node .github/scripts/check-agent-docs.mjs` only catches an identical title.
