//! The orchestrator answers the model's `memory.remember`: it
//! keeps the preference or procedure through the
//! [`Memory`](crate::memory::Memory) service, then says in a notice what was
//! remembered and how to forget it. The turn's own flow and the permission
//! gate's checks are elsewhere: this is the effect.

use std::sync::{Arc, Weak};

use async_trait::async_trait;
use jarvis_protocol::{Lang, NoticeLevel};

use super::Orchestrator;
use crate::events::Delivery;
use crate::memory_tool::{MemoryControl, MemoryLink, Remembered};
use crate::messages;

impl Orchestrator {
    /// Answers the `memory.remember` of the loop that holds `link`.
    pub fn answer_memory_tool(self: &Arc<Self>, link: &MemoryLink) {
        let weak: Weak<Self> = Arc::downgrade(self);
        link.bind(weak);
    }
}

#[async_trait]
impl MemoryControl for Orchestrator {
    async fn remember(self: Arc<Self>, item: Remembered) -> Result<String, String> {
        // Read under the lock, then let it go: the write waits.
        let now = self.shared.lock().now();
        match item {
            Remembered::Preference(text) => {
                match self.memory.remember_preference(text.clone(), now).await {
                    Ok(true) => {
                        let lang = self.settings().language;
                        self.bus.notify(
                            NoticeLevel::Info,
                            remembered(lang, &text),
                            Delivery::Shown,
                        );
                        Ok("The preference was remembered.".to_owned())
                    }
                    // The user turned the memory off: nothing is kept, and neither
                    // the model nor the receipt (ADR-0132) may say it was.
                    Ok(false) => Err("the memory is off: nothing was remembered".to_owned()),
                    Err(err) => {
                        // No content in the log (ENF-10).
                        tracing::error!(error = %err, "cannot remember the preference");
                        Err("the preference could not be remembered".to_owned())
                    }
                }
            }
            Remembered::Procedure { task, steps } => {
                match self
                    .memory
                    .remember_procedure(task.clone(), steps, now)
                    .await
                {
                    Ok(true) => {
                        let lang = self.settings().language;
                        self.bus.notify(
                            NoticeLevel::Info,
                            remembered_procedure(lang, &task),
                            Delivery::Shown,
                        );
                        Ok("The procedure was remembered.".to_owned())
                    }
                    Ok(false) => Err("the memory is off: nothing was remembered".to_owned()),
                    Err(err) => {
                        // No task or steps in the log (ENF-10).
                        tracing::error!(error = %err, "cannot remember the procedure");
                        Err("the procedure could not be remembered".to_owned())
                    }
                }
            }
        }
    }
}

/// What the HUD says of a preference just remembered, and where to erase it.
fn remembered(lang: Lang, text: &str) -> String {
    messages::preference_noted(lang, text)
}

/// What the HUD says of a procedure just remembered, and where to edit or erase it.
fn remembered_procedure(lang: Lang, task: &str) -> String {
    messages::procedure_noted(lang, task)
}

#[cfg(test)]
mod tests {
    use super::{Lang, remembered, remembered_procedure};

    #[test]
    fn a_remembered_preference_is_told_in_the_settings_language() {
        assert_eq!(
            remembered(Lang::En, "short answers"),
            "Noted: short answers. To forget it, open the memory settings."
        );
        assert_eq!(
            remembered(Lang::Fr, "réponses courtes"),
            "C'est noté : réponses courtes. Pour l'oublier, ouvre « Écoute et mémoire »."
        );
    }

    #[test]
    fn a_remembered_procedure_is_told_in_the_settings_language() {
        assert_eq!(
            remembered_procedure(Lang::En, "revision sheet"),
            "Procedure noted for “revision sheet”. To edit or forget it, open the memory settings."
        );
        assert_eq!(
            remembered_procedure(Lang::Fr, "fiche de révision"),
            "Procédure notée pour « fiche de révision ». Pour la modifier ou l'oublier, ouvre « Écoute et mémoire »."
        );
    }
}
