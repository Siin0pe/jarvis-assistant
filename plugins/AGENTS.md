# AGENTS.md: plugins/

Rules for work on the plugins (MCP servers) and the host that runs them. The root [AGENTS.md](../AGENTS.md) and the theme files of [docs/rules/](../docs/rules/README.md) apply as well. A rule is added here in the same change that fixes the mistake ([how](../docs/rules/README.md#adding-a-rule)).

- **A plugin that acts between tool calls sends its notices from a task started in `on_initialized`**: that is the only point its server gets the client's peer, and a reminder comes due with no call at all; the task's notice queue is bounded and the scheduler waits when it is full, so none is dropped (JAR-38).
- **Give every event its plugin scope in the same change**: `onboarding.state` reached `EVENT_TYPES` without `event_scope` (JAR-261), so no plugin could subscribe to it and `every_event_has_a_widget_scope` failed on the branch; found starting JAR-262 on it, and fixed there.
- **A reminder rings at least once: show it, then mark it rung and save**: saving first was tried to keep a crash from ringing it twice, but a failed save then left it marked in memory and never shown, and a client gone halfway lost the rest of the batch; a reminder lost is worse than one rung twice, so `schedule` sends, marks only what was sent, and saves (`a_reminder_is_shown_even_when_its_save_fails`, `reminders_not_shown_to_a_client_gone_stay_due`, JAR-312).
