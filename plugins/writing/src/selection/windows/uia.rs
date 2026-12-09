//! UI Automation: the text the focused application has selected.

#![expect(
    unsafe_code,
    reason = "UI Automation is an unsafe COM API, wrapped in the smallest safe seam"
)]

use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationTextPattern, UIA_TextPatternId,
};
use windows::core::{IUnknown, Interface};

/// The selected text, or `None` when the focused element has no text pattern,
/// no selection, or UI Automation refuses. The caller then falls back on the
/// clipboard.
pub(super) fn selection() -> Option<String> {
    // SAFETY: every call is on the thread's own OLE apartment, and each
    // interface lives no longer than this function.
    unsafe {
        let automation: IUIAutomation =
            CoCreateInstance(&CUIAutomation, None::<&IUnknown>, CLSCTX_INPROC_SERVER).ok()?;
        let element = automation.GetFocusedElement().ok()?;
        let pattern: IUIAutomationTextPattern = element
            .GetCurrentPattern(UIA_TextPatternId)
            .ok()?
            .cast()
            .ok()?;
        let ranges = pattern.GetSelection().ok()?;
        let count = ranges.Length().ok()?;
        let mut parts = Vec::new();
        for index in 0..count {
            let range = ranges.GetElement(index).ok()?;
            let text = range.GetText(-1).ok()?;
            parts.push(String::try_from(&text).ok()?);
        }
        let all = parts.join("\n");
        (!all.trim().is_empty()).then_some(all)
    }
}
