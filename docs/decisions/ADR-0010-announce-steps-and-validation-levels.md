# ADR-0010: Announce tool steps and choose a validation level

- Status: Accepted; the validation levels (points 3 and 4) superseded by [ADR-0084](ADR-0084-tool-permission-set-by-the-user.md): each tool has a permission the user sets, no global mode; « protected folders are refused at every level » (point 4) superseded by [ADR-0028](ADR-0028-protected-folders-asked.md); the announcement of point 1 is written apart from the summaries since [ADR-0079](ADR-0079-announcement-written-to-be-heard.md)
- Date: 2026-12-03
- Tickets: JAR-2, JAR-6, JAR-8
- Supersedes: the confirmation settings of [ADR-0007](ADR-0007-permission-gate-and-tool-inputs.md) ("Confirmation can be turned off, or set to 'always allow' per command" and "Turning all confirmations off is a separate, explicit setting"). The rest of ADR-0007 stands.

## Context

ADR-0007 gives the user one switch: confirmations on (for deletions, system commands, mails and invitations) or off. In review, the user asked for two more things: always know what Jarvis is about to do before it does it, and be able to validate more than the sensitive actions when they want to. A per-call card also made a step of several calls ask several times.

## Decision

1. **Announce, then validate.** Before running the tool calls of one model response (a step), the core publishes `tool.plan` with one sentence, « Je vais … », built from the tools' `summary` templates and the canonical arguments, without a model call. It is shown, and spoken when the voice is on. A step made only of read-only calls that need no validation is not announced.
2. **One card per step.** When a call of the step needs validation, `permission.request` carries the announced plan and asks « Je continue ? ». The user answers by voice or text (« oui », « non »), on the card, or from the CLI, and can refuse some calls only (`rejected`). What is validated is what runs (ADR-0007, input handling §5).
3. **Four validation levels** (`ValidationMode`), chosen by the user:
   - `off`: nothing is validated; turning it on shows a warning (as ADR-0007's separate setting did);
   - `sensitive` (**default**): the actions of ADR-0007 rule 2 (deletion, system command, mail, invitation);
   - `actions`: also every tool that is not `read_only`;
   - `all`: every tool call.
4. **Unchanged from ADR-0007:** protected folders are refused at every level, and "always allow" on a tool that asks for confirmation applies to one precise value of one argument, never to the whole tool (`PermissionRule::check` refuses it; a whole-tool rule is allowed only for tools that ask for no confirmation).

## Consequences

- The default behaves as ADR-0007: the same actions ask, nothing else does.
- The user sees every modifying step before it runs, even with validation off, and can interrupt it.
- **Latency (ENF-01, first word under 1.5 s).** The announcement is the first sentence of the step, so the first word heard is the announcement itself, not later than the answer would have been; it adds about one sentence of speech (≈ 1 s) before the tools run, only for modifying steps. JAR-6 measures first word and step duration with and without the spoken announcement; if a step type exceeds the budget, its announcement is shown and not spoken.
- One more setting on the permissions screen.

## Sources

- Project specification, §6.6 and ENF-01.
- [ADR-0007](ADR-0007-permission-gate-and-tool-inputs.md).
- [OWASP LLM06 Excessive Agency](https://genai.owasp.org/llmrisk/llm062025-excessive-agency/): keep a human in the loop for high-impact actions.
