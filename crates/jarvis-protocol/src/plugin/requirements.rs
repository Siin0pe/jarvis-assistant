//! What the plugins of a build need of one another (`[plugin] requires`,
//! ADR-0237): which plugins turning one on turns on, which turning one off
//! turns off, and the sets refused, a plugin needed and absent or a cycle.

use std::collections::{BTreeMap, BTreeSet};

use super::manifest::PluginManifest;
use crate::ids::PluginId;

/// Why a plugin cannot be turned on.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RequirementError {
    /// A plugin it needs, directly or through another, is not installed.
    #[error("plugin {plugin_id} needs {requires}, which is not installed")]
    Missing {
        /// The plugin that names it.
        plugin_id: PluginId,
        /// The plugin missing.
        requires: PluginId,
    },
    /// It needs itself through other plugins.
    #[error("plugin {plugin_id} needs itself through the plugins it requires")]
    Cycle {
        /// A plugin of the cycle.
        plugin_id: PluginId,
    },
}

/// The plugins of a build and the plugins each one needs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Requirements {
    needs: BTreeMap<PluginId, Vec<PluginId>>,
}

impl Requirements {
    /// The requirements of `manifests`, the plugins of one build.
    #[must_use]
    pub fn new<'a>(manifests: impl IntoIterator<Item = &'a PluginManifest>) -> Self {
        Self {
            needs: manifests
                .into_iter()
                .map(|manifest| (manifest.plugin.id.clone(), manifest.plugin.requires.clone()))
                .collect(),
        }
    }

    /// What turning `plugin_id` on turns on: the plugins it needs, directly
    /// or not, each one after those it needs, then `plugin_id` itself.
    ///
    /// # Errors
    ///
    /// [`RequirementError::Missing`] when one of them is not installed, or
    /// is `plugin_id` itself unknown; [`RequirementError::Cycle`] when one
    /// needs itself through the others.
    pub fn to_enable(&self, plugin_id: &PluginId) -> Result<Vec<PluginId>, RequirementError> {
        let mut order = Vec::new();
        let mut walking = Vec::new();
        self.visit(plugin_id, plugin_id, &mut walking, &mut order)?;
        Ok(order)
    }

    /// Depth first: `walking` is the path from the plugin asked for, which a
    /// plugin met again closes into a cycle; `order` is what is done.
    fn visit(
        &self,
        plugin_id: &PluginId,
        named_by: &PluginId,
        walking: &mut Vec<PluginId>,
        order: &mut Vec<PluginId>,
    ) -> Result<(), RequirementError> {
        if order.contains(plugin_id) {
            return Ok(());
        }
        if walking.contains(plugin_id) {
            return Err(RequirementError::Cycle {
                // Copies, here and below: the order and the errors outlive the manifests.
                plugin_id: plugin_id.clone(),
            });
        }
        let needs = self
            .needs
            .get(plugin_id)
            .ok_or_else(|| RequirementError::Missing {
                plugin_id: named_by.clone(),
                requires: plugin_id.clone(),
            })?;
        walking.push(plugin_id.clone());
        for required in needs {
            self.visit(required, plugin_id, walking, order)?;
        }
        walking.pop();
        order.push(plugin_id.clone());
        Ok(())
    }

    /// What turning `plugin_id` off turns off: the plugins that need it,
    /// directly or not, each one ahead of those it needs, then `plugin_id`
    /// itself.
    #[must_use]
    pub fn to_disable(&self, plugin_id: &PluginId) -> Vec<PluginId> {
        let mut order = Vec::new();
        let mut seen = BTreeSet::new();
        self.visit_dependents(plugin_id, &mut seen, &mut order);
        order
    }

    fn visit_dependents(
        &self,
        plugin_id: &PluginId,
        seen: &mut BTreeSet<PluginId>,
        order: &mut Vec<PluginId>,
    ) {
        // Copies, here and below: the order outlives the manifests.
        if !seen.insert(plugin_id.clone()) {
            return;
        }
        for (dependent, needs) in &self.needs {
            if needs.contains(plugin_id) {
                self.visit_dependents(dependent, seen, order);
            }
        }
        order.push(plugin_id.clone());
    }

    /// Checks every plugin of the set: each one it needs is there, and none
    /// needs itself.
    ///
    /// # Errors
    ///
    /// The first plugin that cannot be turned on, as [`to_enable`](Self::to_enable)
    /// says it.
    pub fn check(&self) -> Result<(), RequirementError> {
        self.needs
            .keys()
            .try_for_each(|plugin_id| self.to_enable(plugin_id).map(drop))
    }
}

#[cfg(test)]
mod tests {
    use super::{PluginId, RequirementError, Requirements};

    fn id(name: &str) -> PluginId {
        PluginId::new(format!("jarvis.{name}"))
    }

    fn set(plugins: &[(&str, &[&str])]) -> Requirements {
        Requirements {
            needs: plugins
                .iter()
                .map(|(name, needs)| (id(name), needs.iter().map(|need| id(need)).collect()))
                .collect(),
        }
    }

    #[test]
    fn turning_one_on_turns_on_what_it_needs_first() {
        let plugins = set(&[
            ("study", &["office"]),
            ("office", &["files"]),
            ("files", &[]),
            ("mail", &[]),
        ]);
        assert_eq!(
            plugins.to_enable(&id("study")),
            Ok(vec![id("files"), id("office"), id("study")])
        );
        assert_eq!(plugins.to_enable(&id("mail")), Ok(vec![id("mail")]));
    }

    #[test]
    fn a_plugin_two_others_need_is_turned_on_once() {
        let plugins = set(&[
            ("study", &["office", "files"]),
            ("office", &["files"]),
            ("files", &[]),
        ]);
        assert_eq!(
            plugins.to_enable(&id("study")),
            Ok(vec![id("files"), id("office"), id("study")])
        );
    }

    #[test]
    fn a_plugin_needed_and_absent_is_named() {
        let plugins = set(&[("study", &["office"]), ("office", &["files"])]);
        assert_eq!(
            plugins.to_enable(&id("study")),
            Err(RequirementError::Missing {
                plugin_id: id("office"),
                requires: id("files"),
            })
        );
        assert!(plugins.check().is_err());
    }

    #[test]
    fn a_cycle_is_refused() {
        let plugins = set(&[("a", &["b"]), ("b", &["c"]), ("c", &["a"]), ("d", &[])]);
        assert_eq!(
            plugins.to_enable(&id("a")),
            Err(RequirementError::Cycle { plugin_id: id("a") })
        );
        assert_eq!(plugins.to_enable(&id("d")), Ok(vec![id("d")]));
        assert!(matches!(
            plugins.check(),
            Err(RequirementError::Cycle { .. })
        ));
    }

    #[test]
    fn turning_one_off_turns_off_what_needs_it_first() {
        let plugins = set(&[
            ("study", &["office"]),
            ("office", &["files"]),
            ("files", &[]),
            ("mail", &[]),
        ]);
        assert_eq!(
            plugins.to_disable(&id("files")),
            vec![id("study"), id("office"), id("files")]
        );
        assert_eq!(plugins.to_disable(&id("mail")), vec![id("mail")]);
    }

    #[test]
    fn a_set_with_every_need_met_passes() {
        let plugins = set(&[("study", &["office"]), ("office", &[])]);
        assert_eq!(plugins.check(), Ok(()));
    }
}
