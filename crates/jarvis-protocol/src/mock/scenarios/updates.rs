//! The update of Jarvis found and downloaded: a check, the bytes
//! as they arrive, then the version ready to install, with its notes.

use crate::event::{Event, EventEnvelope};
use crate::update::UpdateState;

use super::script::Script;

/// The notes of the example release, as a release body may hold them.
const NOTES: &str = "- Les modèles d'e-mails acceptent les pièces jointes\n\
- L'orbe se cache quand une vidéo passe en plein écran\n\
- Réponse vocale plus rapide sur les phrases courtes\n\
\n\
Le modèle de langage ne change pas : rien d'autre à télécharger.";

/// A core at rest; `update.check` finds 0.2.0, which downloads and is ready
/// 4 s in. The package is 84 MB, the size the mockup shows.
#[must_use]
pub fn updates() -> Vec<EventEnvelope> {
    Script::new(None)
        .after(
            0,
            Event::UpdateState {
                state: UpdateState::Checking,
            },
        )
        .after(
            1_500,
            Event::UpdateState {
                state: UpdateState::Downloading {
                    version: "0.2.0".to_owned(),
                    done_bytes: crate::Bytes::new(20_000_000),
                    total_bytes: Some(crate::Bytes::new(84_000_000)),
                },
            },
        )
        .after(
            1_500,
            Event::UpdateState {
                state: UpdateState::Downloading {
                    version: "0.2.0".to_owned(),
                    done_bytes: crate::Bytes::new(84_000_000),
                    total_bytes: Some(crate::Bytes::new(84_000_000)),
                },
            },
        )
        .after(
            1_000,
            Event::UpdateState {
                state: UpdateState::Ready {
                    version: "0.2.0".to_owned(),
                    notes: NOTES.to_owned(),
                    size_bytes: Some(crate::Bytes::new(84_000_000)),
                },
            },
        )
        .done()
}
