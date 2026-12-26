# ADR-0095: A plugin names the plugins it needs, turned on and off with it

- Status: Proposed, « Fonctions » confirmation superseded by [ADR-0160](ADR-0160-turn-off-plugin-without-confirmation.md)
- Date: 2026-12-13
- Ticket: JAR-403

## Context

Some requests take the tools of several plugins: a revision sheet of the course open in Word takes Bureautique's `office.list_open` to find the course's path, then Révisions' `study.read_course` and `study.write_sheet`, and Bureautique's `docx.edit_file` to change the sheet afterwards. With Révisions on and Bureautique off, the model cannot do it and the user does not know why. The model also has to know which tool comes first.

## Decision

- **Declared in the manifest.** `[plugin] requires` lists the plugins it needs by id (`requires = ["jarvis.office"]`), read with `deny_unknown_fields` like the rest of the manifest. A plugin that lists itself (`ManifestError::RequiresItself`), one listed twice (`Duplicate`, `requirement`) or an id that is not `jarvis.<name>` (`BadRequirement`) is refused.
- **A rule of the set of plugins.** `jarvis_protocol::Requirements`, built from the manifests of the build, says what turning a plugin on turns on (`to_enable`: what it needs, directly or not, each one after what it needs, then itself) and what turning one off turns off (`to_disable`: what needs it, directly or not, each one ahead of what it needs, then itself). A plugin needed and not installed (`RequirementError::Missing`) and a plugin that needs itself through others (`Cycle`) are refused.
- **On with what it needs.** `plugin.enable` turns on, in that order, every plugin `to_enable` names that is off, and records each choice. A plugin needed and absent, or a cycle, turns nothing on: `CommandError::PluginRequirementMissing` or `PluginRequirementCycle`, which « Fonctions » says in one sentence. At start, a plugin on starts what it needs too, without recording it; one whose needs cannot be met stays off, with a line in the log.
- **Off with what needs it.** `plugin.disable` turns off every plugin `to_disable` names that runs, then the plugin asked for, and records each choice: no plugin runs without what it needs. « Fonctions » asks first, in the plugin's page: « Révisions a besoin de Bureautique. », with « Désactiver les deux » (« Tout désactiver » for more than one) and « Annuler ».
- **Shown at the switch.** A plugin off whose needs are off says under its name « Active aussi : Bureautique ».
- **Shipped together.** The release refuses to stage a shipped plugin that requires one not shipped (`plugins-bundle/plan.mjs`, `unshippedRequirements`); a test reads every manifest of `plugins/` and checks the set (`crates/jarvis-protocol/tests/plugins.rs`).
- **The model learns the order from the plugin.** A tool's description says which tool gives its input and which one comes next (`study.read_course`: « For a course open in Word or PowerPoint, office.list_open gives its full path first »), and a skill of the plugin gives the whole chain (`plugins/study/skills/revision-sheet.md`), listed in the system prompt by its first line and read with `load_skill`. The core's prompt gains no line of its own.
- **First requirement: Révisions needs Bureautique.**

## Consequences

- `PROTOCOL_VERSION` is 45: `PluginMeta` has `requires`, `CommandError` has `plugin_requirement_missing` and `plugin_requirement_cycle`.
- A plugin turned on for another stays on when that other is turned off: the user turns it off in its own page.
- A plugin given up after its crashes does not turn off those that need it; their calls to its tools fail as for any plugin off.
- The study plugin ships a skills folder, staged and checked in the installer like any other.

## Not decided here

- A requirement on one plugin among several (« Gmail or Outlook »): a template of mail needs one mail plugin among several, and Jarvis ships none.
- The model's use of the chain, measured on the tools bench.
