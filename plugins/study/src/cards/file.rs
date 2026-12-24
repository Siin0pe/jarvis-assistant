//! `cards.json` on disk: its version and the crash-safe write. Blocking: the
//! server calls these on a blocking thread.

use std::fs;
use std::io::{self, Write as _};
use std::path::Path;

use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

use super::Cards;
use super::card::Card;
use crate::error::StudyError;

/// Name of the file in the plugin's folder.
pub(crate) const FILE_NAME: &str = "cards.json";

/// The version this build writes and reads.
const VERSION: u32 = 1;

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct File {
    version: u32,
    #[serde(default)]
    cards: Vec<StoredCard>,
}

/// A card as the file holds it, its date written `2026-12-14`.
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoredCard {
    id: u32,
    deck: String,
    front: String,
    back: String,
    level: u8,
    due: String,
}

impl Cards {
    /// The record of `folder`; no file means no card.
    ///
    /// # Errors
    ///
    /// [`StudyError::Io`] when the file cannot be read, and
    /// [`StudyError::Stored`] when it is not one this build can use: each
    /// card goes through the checks of one the user adds, so a file edited
    /// by hand holds no card the plugin refuses.
    pub(crate) fn load(folder: &Path) -> Result<Self, StudyError> {
        let path = folder.join(FILE_NAME);
        let shown = path.display().to_string();
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(source) => {
                return Err(StudyError::Io {
                    path: shown,
                    source,
                });
            }
        };
        let stored = |reason: String| StudyError::Stored {
            path: shown.clone(),
            reason,
        };
        // The reason names where the file is wrong, never its text: it holds
        // the user's cards.
        let file: File = serde_json::from_slice(&bytes).map_err(|error| {
            stored(format!(
                "{:?} at line {}, column {}",
                error.classify(),
                error.line(),
                error.column()
            ))
        })?;
        if file.version != VERSION {
            return Err(stored(format!(
                "version {}, and this build reads version {VERSION}",
                file.version
            )));
        }
        let mut cards = Self::default();
        for card in file.cards {
            let due: Date = card
                .due
                .parse()
                .map_err(|error| stored(format!("card {}: its date: {error}", card.id)))?;
            if !(1..=super::LAST_BOX).contains(&card.level) {
                return Err(stored(format!("card {}: no box {}", card.id, card.level)));
            }
            if cards.cards.iter().any(|known| known.id == card.id) {
                return Err(stored(format!("the number {} is held twice", card.id)));
            }
            cards
                .add(&card.deck, &card.front, &card.back, due)
                .map(|_added| ())
                .map_err(|error| stored(format!("card {}: {error}", card.id)))?;
            // The card keeps its own number and box, not a new card's.
            if let Some(last) = cards.cards.last_mut() {
                last.id = card.id;
                last.level = card.level;
            }
        }
        Ok(cards)
    }

    /// Writes the record, crash safe: a temporary file in the same folder,
    /// synced, then renamed into place, as `jarvis.reminders` writes its file.
    ///
    /// # Errors
    ///
    /// [`StudyError::Save`] when the folder or the file cannot be written.
    pub(crate) fn save(&self, folder: &Path) -> Result<(), StudyError> {
        let path = folder.join(FILE_NAME);
        let shown = path.display().to_string();
        let failed = |source: io::Error| StudyError::Save {
            path: shown.clone(),
            source,
        };
        fs::create_dir_all(folder).map_err(failed)?;
        let file = File {
            version: VERSION,
            cards: self.cards.iter().map(StoredCard::from).collect(),
        };
        let mut temporary = NamedTempFile::new_in(folder).map_err(failed)?;
        serde_json::to_writer_pretty(&mut temporary, &file)
            .map_err(|error| failed(io::Error::other(error)))?;
        temporary.write_all(b"\n").map_err(failed)?;
        temporary.as_file().sync_all().map_err(failed)?;
        // `keep` then `std::fs::rename`, for the reasons `jarvis.reminders`'
        // store gives: `persist` is refused on Windows while the file is read,
        // and `keep` clears the temporary attribute first.
        let kept = temporary
            .into_temp_path()
            .keep()
            .map_err(|error| failed(error.error))?;
        if let Err(source) = fs::rename(&kept, &path) {
            if let Err(cleanup) = fs::remove_file(&kept) {
                // A leftover temporary file is harmless: the next load reads
                // `cards.json` only. The rename's error is the one to report.
                drop(cleanup);
            }
            return Err(failed(source));
        }
        Ok(())
    }
}

impl From<&Card> for StoredCard {
    fn from(card: &Card) -> Self {
        // Copies: the cards stay in memory after the save.
        Self {
            id: card.id,
            deck: card.deck.clone(),
            front: card.front.clone(),
            back: card.back.clone(),
            level: card.level,
            due: card.due.to_string(),
        }
    }
}
