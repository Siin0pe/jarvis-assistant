//! The revision cards' record as the server keeps it: the cards in memory,
//! under one lock, and `cards.json` in the plugin's folder.

use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use jiff::civil::Date;
use serde::Deserialize;
use tokio::sync::Mutex;

use crate::StudyError;
use crate::cards::Cards;

/// The arguments of `study.decks`, from the model.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct DecksArgs {}

/// The arguments of `study.cards_due`, from the model.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct DueArgs {
    #[serde(default)]
    deck: Option<String>,
}

/// The arguments of `study.add_card`, from the model.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AddCardArgs {
    deck: String,
    front: String,
    back: String,
}

/// The arguments of `study.review_card`, from the model.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ReviewArgs {
    id: u32,
    known: bool,
}

/// The cards and the folder of their file.
#[derive(Debug)]
pub(crate) struct Record {
    folder: PathBuf,
    cards: Arc<Mutex<Cards>>,
}

impl Record {
    /// The record of `folder`.
    ///
    /// # Errors
    ///
    /// [`StudyError`] when `cards.json` cannot be read or is not one this
    /// build can use.
    pub(crate) fn open(folder: PathBuf) -> Result<Self, StudyError> {
        let cards = Cards::load(&folder)?;
        Ok(Self {
            folder,
            cards: Arc::new(Mutex::new(cards)),
        })
    }

    /// The decks, with their cards and the cards due today.
    pub(super) async fn decks(&self, _: DecksArgs) -> Result<String, StudyError> {
        Ok(self.cards.lock().await.decks_text(today()))
    }

    /// The cards due today.
    pub(super) async fn due(&self, arguments: DueArgs) -> Result<String, StudyError> {
        let deck = arguments.deck;
        self.cards.lock().await.due_text(today(), deck.as_deref())
    }

    /// Adds a card, due today.
    pub(super) async fn add(&self, arguments: AddCardArgs) -> Result<String, StudyError> {
        let today = today();
        self.change(move |cards| {
            let card = cards.add(&arguments.deck, &arguments.front, &arguments.back, today)?;
            Ok(format!(
                "Card {} added to « {} », due today.",
                card.id, card.deck
            ))
        })
        .await
    }

    /// Counts one review of a card.
    pub(super) async fn review(&self, arguments: ReviewArgs) -> Result<String, StudyError> {
        let today = today();
        self.change(move |cards| {
            let card = cards.review(arguments.id, arguments.known, today)?;
            Ok(format!(
                "Card {} counted {}: next review on {}.",
                card.id,
                if arguments.known {
                    "known"
                } else {
                    "not known"
                },
                card.due
            ))
        })
        .await
    }

    /// Applies `change` to the cards and saves them; the cards in memory
    /// change only once they are saved. The save runs in a task of its own
    /// that holds the lock, so a call cancelled meanwhile never lets two
    /// saves land out of order.
    async fn change(
        &self,
        change: impl FnOnce(&mut Cards) -> Result<String, StudyError> + Send + 'static,
    ) -> Result<String, StudyError> {
        let mut guard = Arc::clone(&self.cards).lock_owned().await;
        let folder = self.folder.clone();
        let shown = folder.display().to_string();
        let task = tokio::spawn(async move {
            let mut next = guard.clone();
            let said = change(&mut next)?;
            let at = folder.display().to_string();
            let saved = tokio::task::spawn_blocking(move || next.save(&folder).map(|()| next))
                .await
                .map_err(|error| StudyError::Save {
                    path: at,
                    source: io::Error::other(error),
                })??;
            *guard = saved;
            Ok(said)
        });
        task.await.map_err(|error| StudyError::Save {
            path: shown,
            source: io::Error::other(error),
        })?
    }
}

/// Today's date where the user is, in the system's time zone.
fn today() -> Date {
    jiff::ZonedDateTime::now().date()
}
