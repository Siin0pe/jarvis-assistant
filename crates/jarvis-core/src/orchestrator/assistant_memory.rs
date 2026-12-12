//! The orchestrator answers the model's `memory.remember` (JAR-177): it
//! keeps the preference through the [`Memory`](crate::memory::Memory)
//! service, then says in a notice what was remembered and how to forget it.
//! The turn's own flow and the permission gate's checks are elsewhere: this
//! is the effect.

use std::sync::{Arc, Weak};

use async_trait::async_trait;
use jarvis_protocol::{Lang, NoticeLevel};

use super::Orchestrator;
use crate::events::Delivery;
use crate::memory_tool::{MemoryControl, MemoryLink};

impl Orchestrator {
    /// Answers the `memory.remember` of the loop that holds `link`.
    pub fn answer_memory_tool(self: &Arc<Self>, link: &MemoryLink) {
        let weak: Weak<Self> = Arc::downgrade(self);
        link.bind(weak);
    }
}

#[async_trait]
impl MemoryControl for Orchestrator {
    async fn remember(self: Arc<Self>, text: String) -> Result<String, String> {
        // Read under the lock, then let it go: the write waits.
        let now_ms = self.shared.lock().now_ms();
        match self.memory.remember_preference(text.clone(), now_ms).await {
            Ok(true) => {
                let lang = self.settings().language;
                self.bus
                    .notify(NoticeLevel::Info, remembered(lang, &text), Delivery::Shown);
                Ok("The preference was remembered.".to_owned())
            }
            // The user turned the memory off: nothing is kept, and the model
            // is told so rather than believing it was.
            Ok(false) => Ok("The memory is off: nothing was remembered.".to_owned()),
            Err(err) => {
                // No content in the log (ENF-10).
                tracing::error!(error = %err, "cannot remember the preference");
                Err("the preference could not be remembered".to_owned())
            }
        }
    }
}

/// What the HUD says of a preference just remembered, and where to erase it.
fn remembered(lang: Lang, text: &str) -> String {
    match lang {
        Lang::Fr => format!("C'est noté : {text}. Pour l'oublier, ouvre « Écoute et mémoire »."),
        Lang::En => format!("Noted: {text}. To forget it, open the memory settings."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
