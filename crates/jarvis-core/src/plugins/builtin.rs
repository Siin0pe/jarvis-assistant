//! A plugin of the build: a leaf the host and its shared state both read.

use jarvis_protocol::{PluginEngineSpec, PluginManifest};

/// A plugin of the build, as the application read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuiltinPlugin {
    /// Its manifest: surfaces and rights.
    pub manifest: PluginManifest,
    /// What it brings to the engine, `None` for a plugin with no `[engine]`.
    pub engine: Option<PluginEngineSpec>,
    /// Whether the user has it on: their recorded choice, else the
    /// manifest's `defaultEnabled`.
    pub enabled: bool,
    /// The text of its icon's file, listed with it for the HUD to show.
    pub icon_svg: Option<String>,
    /// Whether the team publishes it (ADR-0249): only such a plugin may
    /// declare accounts.
    pub team: bool,
}
