//! The permission gate, read from `permissions.toml` or, before it exists,
//! from the spec's defaults (JAR-8, ADR-0024).

use std::sync::Arc;

use anyhow::Context as _;
use jarvis_core::{EventBus, PermissionGate};
use jarvis_protocol::{PermissionSettings, ValidationMode};
use jarvis_storage::{ConfigPermissions, DataDir, load_permissions};

use crate::system_paths::{SystemPaths, default_protected_folders};

/// The permission gate, on `permissions.toml` or, before it exists, the
/// spec's defaults: confirmations for the sensitive actions, this system's
/// protected folders (JAR-8, ADR-0024).
pub(super) fn permission_gate(data: &DataDir, bus: &EventBus) -> anyhow::Result<PermissionGate> {
    let file = data.permissions_file();
    let settings = load_permissions(&file)
        .with_context(|| format!("permissions: cannot read {}", file.display()))?
        .unwrap_or_else(|| PermissionSettings {
            revision: 0,
            validation: ValidationMode::default(),
            rules: Vec::new(),
            protected_folders: default_protected_folders(),
            forbidden_folders: Vec::new(),
        });
    PermissionGate::new(
        bus.clone(),
        Arc::new(SystemPaths),
        Arc::new(ConfigPermissions::new(&file)),
        &data.root().to_string_lossy(),
        settings,
    )
    .with_context(|| {
        format!(
            "permissions: {} cannot be used (a folder that cannot be resolved, or a rule \
             that is refused)",
            file.display()
        )
    })
}
