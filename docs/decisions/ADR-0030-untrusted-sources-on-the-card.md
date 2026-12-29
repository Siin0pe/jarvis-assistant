# ADR-0030: The card names the text from outside a step may come from

- Status: Accepted; « what ran without a card still does » (point 3): an exception for `memory.remember` is proposed in [ADR-0057](ADR-0057-preferences-remembered-by-a-tool.md); the « oui » said aloud to such a card is set by [ADR-0106](ADR-0106-spoken-yes-to-a-step-heard.md); a procedure is refused, not asked, after such text ([ADR-0181](ADR-0181-spoken-procedures-in-memory.md))
- Date: 2026-12-06
- Tickets: JAR-122

## Context

[ADR-0028](ADR-0028-protected-folders-asked.md) lets the user open a protected folder with one « oui », for that access only. Its known risk is indirect prompt injection: the model reads a mail, a web page or a file, and that text steers it toward an action the user never asked for. The user then decides on the card, and the card only shows the action.

Asking the model to judge whether a step is safe is no defense: the text that steers the action also steers the judgment. The published defenses act outside the model. CaMeL (Debenedetti et al., 2025) tracks where each value comes from; its annotations « can be used to highlight in the user interface that the piece of text comes from an untrusted source », and its policies ask the user's approval for a flow they flag. In the AgentDojo benchmark it « significantly outperforms » spotlighting (marking untrusted text for the model). OWASP's LLM06:2025 asks for human approval of high-impact actions, enforced outside the model. The user asked on 2026-12-06 for the card to warn when a step follows such a read.

## Decision

1. **A tool's manifest says when its result is text from outside**: `ToolPolicy::untrusted_output` (a mail, a web page, a file). A tool no manifest describes counts as untrusted (its output is unknown); the core's own tools do not.
2. **The agent loop keeps, for the turn, the tools whose results the model has read** (`untrusted_sources`, in the order first read): a call joins it once it ran and its result went to the model, whatever the result says. The permission gate knows the policies and tells the loop (`PlanGate::untrusted_output`); the loop gives the list to the next reviews.
3. **The plan carries them** (`ToolPlan::untrusted_sources`): `tool.plan` and `permission.request` name them, and the HUD's card warns, for example « ⚠ Cette étape suit la lecture de files.read : vérifiez que c'est bien vous qui la demandez. » (JAR-17). Validation itself does not change: what was asked is still asked, what ran without a card still does.
4. Provenance is per turn: a new request starts a new list.

## Consequences

- The warning is computed by the core, not stated by the model: an injected text cannot hide it.
- `ToolPolicy` has a new optional field (default `false`) and `ToolPlan` a new list: the TypeScript bindings change.
- Not done here, open for later: refusing or always asking a step that follows untrusted text (CaMeL's policies), and provenance of each argument value rather than of the whole step.

## Sources

- [Debenedetti et al., « Defeating Prompt Injections by Design » (CaMeL), arXiv:2503.18813](https://arxiv.org/abs/2503.18813): provenance tracking, untrusted text shown in the interface, comparison with spotlighting.
- [OWASP Top 10 for LLM Applications, LLM06:2025 Excessive Agency](https://genai.owasp.org/llmrisk/llm062025-excessive-agency/).
- [ADR-0028](ADR-0028-protected-folders-asked.md).
