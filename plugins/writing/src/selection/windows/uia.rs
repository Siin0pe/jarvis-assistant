//! UI Automation: the text the focused application has selected.

use uiautomation::UIAutomation;
use uiautomation::patterns::UITextPattern;

/// The selected text, or `None` when the focused element has no text pattern,
/// no selection, or UI Automation refuses. The caller then falls back on the
/// clipboard.
pub(super) fn selection() -> Option<String> {
    // Starts COM on this thread, multithreaded, as Microsoft asks of a client
    // of UI Automation. Nothing else here uses COM.
    let automation = UIAutomation::new().ok()?;
    let pattern: UITextPattern = automation.get_focused_element().ok()?.get_pattern().ok()?;
    let parts = pattern
        .get_selection()
        .ok()?
        .iter()
        .map(|range| range.get_text(-1).ok())
        .collect::<Option<Vec<_>>>()?;
    let all = parts.join("\n");
    (!all.trim().is_empty()).then_some(all)
}
