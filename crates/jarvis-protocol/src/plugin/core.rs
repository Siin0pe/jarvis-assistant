//! The core's own plugin (spec §5, principle 1): the id it lists in
//! `plugin.list` and the tools it gives the model itself. A leaf:
//! `plugin/validate.rs` refuses a manifest that claims the id, and the core
//! names the tools through the crate root.

/// Plugin id of the tools the core provides itself.
pub const CORE_PLUGIN: &str = "jarvis.core";

/// Tools the core gives the model, under [`CORE_PLUGIN`]: `ui.show` opens a
/// HUD view, `load_skill` returns a skill's Markdown (spec §6.2),
/// `settings.get` and `settings.set` read and change Jarvis's own settings,
/// never the permissions (JAR-192), `memory.remember` keeps a lasting
/// preference the user states (JAR-177), and `plugins.enable` turns a plugin
/// on again (JAR-176). Reminders are a plugin
/// (`jarvis.reminders`), not the core (spec §5, principle 1).
pub const CORE_TOOLS: &[&str] = &[
    "ui.show",
    "load_skill",
    "settings.get",
    "settings.set",
    "memory.remember",
    "plugins.enable",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_core_plugin_and_its_tools_are_named() {
        assert_eq!(CORE_PLUGIN, "jarvis.core");
        assert_eq!(
            CORE_TOOLS,
            [
                "ui.show",
                "load_skill",
                "settings.get",
                "settings.set",
                "memory.remember",
                "plugins.enable"
            ]
        );
    }
}
