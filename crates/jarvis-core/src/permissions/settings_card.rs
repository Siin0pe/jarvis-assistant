//! The words of a `settings.set` on the plan and its card (JAR-214): the
//! setting's name, the value in use and the new one, in the turn's language,
//! where the tool's template could only show the key and the raw value. The
//! sentence Jarvis says is written in `spoken`.

use jarvis_protocol::{AlwaysOffer, Lang, PlannedCall};

use crate::agent::PlanFacts;
use crate::settings_tool::{self, Setting, wording};

/// Rewrites each `settings.set` of `calls` for the user.
pub(super) fn word(calls: &mut [PlannedCall], facts: &PlanFacts<'_>) {
    for planned in calls {
        let Some((setting, text)) = question(facts.lang, planned, facts) else {
            continue;
        };
        planned.call.summary = Some(text.clone());
        planned.summary = text;
        // What « always » keeps: the setting, under its name.
        planned.value = (planned.always != AlwaysOffer::Never)
            .then(|| wording::name(facts.lang, setting).to_owned());
    }
}

/// The setting `planned` changes and the question about it in `lang`; `None`
/// for any other call (the gate already refused a change it cannot read).
fn question(
    lang: Lang,
    planned: &PlannedCall,
    facts: &PlanFacts<'_>,
) -> Option<(&'static Setting, String)> {
    if !settings_tool::is_set(&planned.call) {
        return None;
    }
    let change = settings_tool::change(&planned.call.arguments).ok()?;
    let now = facts.settings_now.get(&planned.call.id);
    let text = wording::question(lang, change.setting, &change.after, now);
    Some((change.setting, text))
}
