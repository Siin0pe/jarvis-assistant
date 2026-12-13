//! The words of a `settings.set` on the plan and its card: the
//! setting's name, the value in use and the new one, in the turn's language,
//! where the tool's template could only show the key and the raw value. The
//! sentence Jarvis says is written in `spoken`.

use jarvis_protocol::{Lang, PlannedCall};

use crate::agent::PlanFacts;
use crate::settings_tool::{self, wording};

/// Rewrites each `settings.set` of `calls` for the user.
pub(super) fn word(calls: &mut [PlannedCall], facts: &PlanFacts<'_>) {
    for planned in calls {
        let Some(text) = question(facts.lang, planned, facts) else {
            continue;
        };
        planned.call.summary = Some(text.clone());
        planned.summary = text;
        // The sentence names the setting; the internal key is never shown.
        planned.value = None;
    }
}

/// The question about the setting `planned` changes, in `lang`; `None` for
/// any other call (the gate already refused a change it cannot read).
fn question(lang: Lang, planned: &PlannedCall, facts: &PlanFacts<'_>) -> Option<String> {
    if !settings_tool::is_set(&planned.call) {
        return None;
    }
    let change = settings_tool::change(&planned.call.arguments).ok()?;
    let now = facts.settings_now.get(&planned.call.id);
    Some(wording::question(lang, change.setting, &change.after, now))
}
