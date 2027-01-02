//! The native dialog that confirms a local MCP server's exact command before
//! Jarvis records it (ADR-0238). The HUD never asks this question: the text
//! comes from the core through a port and the shell shows it with the
//! system's own dialog. Without a bound application, nothing is allowed.

use std::sync::{Arc, OnceLock};

use async_trait::async_trait;
use jarvis_protocol::{
    Catalogues, ConnectionArgument, ConnectionCommand, ConnectionConsent, Lang, MessageArgs,
};
use tauri::AppHandle;
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

/// Shows the native confirmation dialog once Tauri is built.
pub(crate) struct NativeConsent {
    app: OnceLock<AppHandle>,
    language: Arc<dyn Fn() -> Lang + Send + Sync>,
    catalogues: Arc<Catalogues>,
}

impl NativeConsent {
    /// A dialog reading the current language from `language` and the shell's
    /// catalogues.
    #[must_use]
    pub(crate) fn new(
        language: Arc<dyn Fn() -> Lang + Send + Sync>,
        catalogues: Arc<Catalogues>,
    ) -> Self {
        Self {
            app: OnceLock::new(),
            language,
            catalogues,
        }
    }

    /// Gives the dialog the application, once Tauri is built.
    pub(crate) fn bind(&self, app: &AppHandle) {
        if self.app.set(app.clone()).is_err() {
            tracing::debug!("the local connection consent was bound twice");
        }
    }

    fn say(&self, lang: Lang, id: &'static str) -> String {
        self.catalogues
            .format(lang, id, &MessageArgs::new())
            .unwrap_or_else(|err| {
                tracing::warn!(error = %err, id, "cannot format a shell text");
                // A copy, only when the catalogues fail: the id is a constant.
                id.to_owned()
            })
    }
}

#[async_trait]
impl ConnectionConsent for NativeConsent {
    async fn confirm_local(
        &self,
        command: &ConnectionCommand,
        args: &[ConnectionArgument],
    ) -> bool {
        let Some(app) = self.app.get().cloned() else {
            return false;
        };
        let lang = (self.language)();
        let line = command_line(command, args);
        let message = format!(
            "{}\n\n{line}\n\n{}",
            self.say(lang, "local-program-intro"),
            self.say(lang, "local-program-warning")
        );
        let title = self.say(lang, "local-program-title");
        let allow = self.say(lang, "local-program-allow");
        let cancel = self.say(lang, "local-program-cancel");
        tokio::task::spawn_blocking(move || {
            app.dialog()
                .message(message)
                .title(title)
                .kind(MessageDialogKind::Warning)
                .buttons(MessageDialogButtons::OkCancelCustom(allow, cancel))
                .blocking_show()
        })
        .await
        .unwrap_or(false)
    }
}

/// The exact program and its arguments, joined as the user typed them.
fn command_line(command: &ConnectionCommand, args: &[ConnectionArgument]) -> String {
    let mut line = command.as_str().to_owned();
    for arg in args {
        line.push(' ');
        line.push_str(arg.as_str());
    }
    line
}

#[cfg(test)]
mod tests {
    use super::{
        Arc, ConnectionArgument, ConnectionCommand, ConnectionConsent, Lang, NativeConsent,
        command_line,
    };

    #[test]
    fn the_dialog_shows_the_whole_command_and_its_arguments() {
        let command = ConnectionCommand::new("npx").unwrap();
        let args = [
            ConnectionArgument::new("-y").unwrap(),
            ConnectionArgument::new("@example/notes").unwrap(),
        ];
        assert_eq!(command_line(&command, &args), "npx -y @example/notes");
    }

    #[tokio::test]
    async fn without_a_bound_dialog_nothing_is_allowed() {
        let catalogues = Arc::new(crate::i18n::catalogues().unwrap());
        let consent = NativeConsent::new(Arc::new(|| Lang::Fr), catalogues);
        let command = ConnectionCommand::new("npx").unwrap();
        assert!(!consent.confirm_local(&command, &[]).await);
    }
}
