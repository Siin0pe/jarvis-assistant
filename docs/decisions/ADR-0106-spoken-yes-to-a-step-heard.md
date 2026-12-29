# ADR-0106: A spoken « oui » answers a card after text from outside when Jarvis said its step aloud and the step stays on the computer

- Status: Accepted; amends point 3 of [ADR-0030](ADR-0030-untrusted-sources-on-the-card.md) for the spoken « oui »; « without untrusted sources, it is true » (point 1) superseded by [ADR-0156](ADR-0156-spoken-yes-needs-the-whole-announcement.md); a card that teaches a procedure takes its « oui » on screen only ([ADR-0183](ADR-0183-spoken-procedures-in-memory.md))
- Date: 2026-12-14
- Ticket: JAR-443

## Context

[ADR-0030](ADR-0030-untrusted-sources-on-the-card.md) names on the card the tools whose text from outside the model read during the turn (a mail, a web page, a file, the text selected in another application). The core then takes a « oui » for that card on screen only (`SpokenAnswer::OnScreenOnly`): the warning is shown, never said, so a « oui » said aloud would answer a card the user did not see.

With the writing plugin, every replacement follows such a read: `writing.get_selection` returns the selected text, and `writing.replace_selection` is asked on a card. The user, who asked by voice, cannot answer by voice. Answering on screen has a cost of its own on Windows: a click on the card activates Jarvis's window, which takes the focus from the application where the text is selected.

Jarvis says each step aloud as its card opens (ADR-0010, ADR-0079): « Je vais remplacer « hello world » par « Bonjour le Monde », je le fais ? ». That sentence comes from the step's summary, filled by the core from the call's arguments, not from the model's words. A « oui » that follows it answers what the user heard.

The risk ADR-0030 addresses is indirect prompt injection: a text read from outside steers the model toward an action the user did not ask for. OWASP's LLM06:2025 asks for a human approval of high-impact actions, enforced outside the model. The steps that carry the most harm after an injection are the ones that send something out of the computer: a mail, an invitation, a call to a service online, or a system command, which can reach the network. A setting about privacy or data sent online, and a plugin turned on, change what Jarvis may send.

## Decision

1. **A card says whether a spoken « oui » answers it**: `PermissionRequest::spoken_yes`, set by `PermissionRequest::new` from the plan. Without untrusted sources, it is true.
2. **After text from outside, a spoken « oui » answers the card only when all three hold**:
   - every step the card asks stays on the computer: `PermissionReason::stays_on_the_computer` is true for a deletion, a change to a document or to the selected text, and a protected folder; false for a system command, a mail, an invitation, a sensitive setting and a service online. A step asked with no reason (a tool set to « Demander », a core step after text from outside) is not known to stay: it is answered on screen;
   - the plan's announcement is said in one sentence (no line break, no mark that ends a sentence followed by more text): a value quoted in it that holds a sentence of its own makes it two, and the card is answered on screen;
   - Jarvis said that sentence aloud: the voice reports the end of the card's question, said whole (`Said::heard_plans`, [ADR-0157](ADR-0157-card-answered-by-voice.md)), and the orchestrator gives these plans to the card with the « oui » (`Cards::decide_open`). With the voice off, a « stop » that cut it, or a voice that refused it, the card is answered on screen.
3. **An announcement past 200 characters is said by the names of its steps** (`ANNOUNCEMENT_CHARS`, the bound past which a transcript is a flow of speech, `FLOW_CHARS`): « Remplacer le texte sélectionné, je le fais ? », each tool by its label, a step of a tool with no label as it is said. The detail stays on the card. That sentence is the one the user hears, so a spoken « oui » to it is taken under point 2, and a step that sends something out is still answered on screen.
4. **A spoken « non » is always taken.**
5. **The HUD's voice hint reads `spokenYes`**: « oui ou non » when the card takes both by voice, « non » otherwise.
6. **The card names each source by its tool's label**, in the turn's language, as « Fonctions » does: the gate writes `ToolPlan::untrusted_sources` from the manifests' labels (« Cette étape suit « Lire le texte sélectionné » »), and a tool no manifest labels keeps its name. The user reads what was read, never a tool's code.
7. Everything else in ADR-0030 holds: the card names the untrusted sources, offers no « always », and the warning is computed by the core.

## Consequences

- The writing plugin's replacement is answered by voice, and the focus stays in the application where the text is selected.
- A step that sends something out of the computer after text from outside is still answered on screen, whatever the voice said.
- `PermissionRequest` has a new field: the TypeScript bindings and the protocol's fixtures change. `Cards::decide_open` takes the plans heard.
- A long selection is never read aloud: past 200 characters, the user hears the action's name and reads the detail on the card.

## Sources

- [OWASP Top 10 for LLM Applications, LLM06:2025 Excessive Agency](https://genai.owasp.org/llmrisk/llm062025-excessive-agency/).
- [Debenedetti et al., « Defeating Prompt Injections by Design » (CaMeL), arXiv:2503.18813](https://arxiv.org/abs/2503.18813): policies that ask the user's approval for a flow from untrusted data to a tool that sends it out.
- [ADR-0030](ADR-0030-untrusted-sources-on-the-card.md), [ADR-0010](ADR-0010-announce-steps-and-validation-levels.md), [ADR-0079](ADR-0079-announcement-written-to-be-heard.md).
