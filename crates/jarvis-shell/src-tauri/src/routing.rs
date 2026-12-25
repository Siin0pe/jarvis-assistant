//! How a command finds its service: each service handles its
//! commands and gives the others back, and [`try_route`] gives a command to
//! each service of a list in turn. A leaf: `assembly` routes the core's
//! services with it, `bridge` the core and the shell's own.

use async_trait::async_trait;
use jarvis_core::{
    ConnectionHost, ModelInstaller, ModelsFolderService, Onboarding, Orchestrator, PermissionGate,
    PluginHost, ServerSearch, StatusBoard, Telemetry, UpdateManager,
};
use jarvis_protocol::{Command, CommandOutcome};

/// A service that handles some commands and gives the others back.
#[async_trait]
pub(crate) trait Handler: Send + Sync {
    /// Handles `command` if it is this service's.
    ///
    /// # Errors
    ///
    /// The command itself, when it is not this service's.
    async fn try_handle(&self, command: Command) -> Result<CommandOutcome, Command>;
}

#[async_trait]
impl Handler for StatusBoard {
    async fn try_handle(&self, command: Command) -> Result<CommandOutcome, Command> {
        Self::try_handle(self, command)
    }
}

#[async_trait]
impl Handler for Orchestrator {
    async fn try_handle(&self, command: Command) -> Result<CommandOutcome, Command> {
        Self::try_handle(self, command).await
    }
}

#[async_trait]
impl Handler for PermissionGate {
    async fn try_handle(&self, command: Command) -> Result<CommandOutcome, Command> {
        Self::try_handle(self, command).await
    }
}

#[async_trait]
impl Handler for Telemetry {
    async fn try_handle(&self, command: Command) -> Result<CommandOutcome, Command> {
        Self::try_handle(self, command).await
    }
}

#[async_trait]
impl Handler for ModelInstaller {
    async fn try_handle(&self, command: Command) -> Result<CommandOutcome, Command> {
        Self::try_handle(self, command).await
    }
}

#[async_trait]
impl Handler for Onboarding {
    async fn try_handle(&self, command: Command) -> Result<CommandOutcome, Command> {
        Self::try_handle(self, command).await
    }
}

#[async_trait]
impl Handler for ModelsFolderService {
    async fn try_handle(&self, command: Command) -> Result<CommandOutcome, Command> {
        Self::try_handle(self, command).await
    }
}

#[async_trait]
impl Handler for UpdateManager {
    async fn try_handle(&self, command: Command) -> Result<CommandOutcome, Command> {
        Self::try_handle(self, command)
    }
}

#[async_trait]
impl Handler for PluginHost {
    async fn try_handle(&self, command: Command) -> Result<CommandOutcome, Command> {
        Self::try_handle(self, command).await
    }
}

#[async_trait]
impl Handler for ConnectionHost {
    async fn try_handle(&self, command: Command) -> Result<CommandOutcome, Command> {
        Self::try_handle(self, command).await
    }
}

#[async_trait]
impl Handler for ServerSearch {
    async fn try_handle(&self, command: Command) -> Result<CommandOutcome, Command> {
        Self::try_handle(self, command).await
    }
}

/// Gives `command` to each of `services` in turn, until one handles it.
///
/// # Errors
///
/// The command itself, when none of them handles it.
pub(crate) async fn try_route(
    services: &[&dyn Handler],
    command: Command,
) -> Result<CommandOutcome, Command> {
    let mut command = command;
    for service in services {
        match service.try_handle(command).await {
            Ok(outcome) => return Ok(outcome),
            Err(given_back) => command = given_back,
        }
    }
    Err(command)
}
