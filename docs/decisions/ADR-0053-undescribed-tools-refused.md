# ADR-0053: A tool no manifest describes never runs

- Status: Proposed
- Date: 2026-12-08
- Ticket: JAR-199

## Context

A plugin's MCP server announces its tools, and its manifest gives each one's policy
(`ToolPolicy`, ADR-0007): why it is confirmed, which arguments are paths, whether it only reads.
A tool the server announced and the manifest left out got a made-up policy: no reason to confirm,
no path argument. In the `off` and `sensitive` modes (the default) it ran with no card, and its
paths were not compared with Jarvis's data folder, the forbidden or the protected folders.

## Decision

The `PermissionGate` refuses a call to a plugin tool no enabled manifest describes, with no
question, in every validation mode and whatever a rule allows. The model is told why. The core's
own tools keep their policies.

## Considered and rejected

- **A card every time, never « toujours »** (the ticket's first proposal). The gate still would not
  know which arguments are paths: a « oui » could let the tool write Jarvis's data folder, which is
  otherwise refused without a question (ADR-0028).
- **Not offering the tool to the model.** It would hide the tool but leave the gate allowing it;
  the check that matters is where calls are authorized. It may be added on top.

## Consequences

- A plugin must list every tool it wants run in `tools` of its manifest, read-only ones included.
- The model is still offered an unlisted tool and learns it is refused only by calling it.
