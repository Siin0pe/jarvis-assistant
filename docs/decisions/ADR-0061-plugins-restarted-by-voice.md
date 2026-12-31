# ADR-0061: A plugin given up is turned on again by voice

- Status: Proposed; « or when the user's validation mode asks » (point 3) superseded by [ADR-0084](ADR-0084-tool-permission-set-by-the-user.md): or when its permission asks; point 2 amended by [ADR-0099](ADR-0099-plugins-off-offered-by-the-model.md); the direct command of point 1 superseded by [ADR-0219](ADR-0219-only-stop-yes-and-no-act-without-the-model.md); the question of point 1 and points 4 and 5 superseded by [ADR-0225](ADR-0225-a-plugin-given-up-is-only-shown.md)
- Date: 2026-12-08
- Ticket: JAR-176

## Context

A plugin given up after its three restarts (spec §6.4) could only be turned on again from the settings. JAR-176 asks for « oui, relance-le » and « Jarvis, réactive le plugin Mail », the same command as the settings' button with no confirmation (ADR-0007), and for no loop when the plugin fails again at once. It left open how: a second core tool, or a direct command on the open notice.

## Decision

1. Both. The answer may be said or typed. The notice ends with « Tu veux que je le relance ? », and the direct command « oui, relance-le » (also « relance-le », « restart it ») turns on the last plugin asked about, without the model. A bare « oui » does not: it may answer a question of the model's. With no plugin waiting, the words go to the model.
2. The core tool `plugins.enable` takes a plugin's name and serves « réactive le plugin Mail ». It is offered only when the build has a plugin. With no card, it restarts only a plugin given up: one the user turned off, or never turned on, turns on only on the user's « oui » on a card ([ADR-0099](ADR-0099-plugins-off-offered-by-the-model.md)), so the model never widens its own rights.
3. `plugins.enable` runs with no card, except when the turn read text from outside (ADR-0030: that text may have asked), or when the user's validation mode asks for every action. « Always » is never offered.
4. The notice is said aloud only while a conversation listens (`listen.state` active) and the answers are spoken; at rest and in a pause it is only shown.
5. « Again at once » is within 10 min of the relaunch, the time after which restarts are forgotten (JAR-7). The notice then says so and asks nothing.

## Consequences

- The question has no time limit: it holds until the user dismisses the notice, or turns the plugin on or off, which closes it.
- Only the last plugin given up is asked about by « relance-le »; the others are named to `plugins.enable`.
