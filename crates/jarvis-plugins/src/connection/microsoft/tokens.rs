//! The only token kept of a Microsoft sign-in, the refresh token, in the
//! system credential store (ADR-0189). Windows keeps 1,280 UTF-16 characters
//! in one value, so a longer one is cut in pieces: they are written under the
//! generation not in use, then the header that names them, then the previous
//! pieces are erased. A stop in between leaves the previous token whole.

use jarvis_protocol::{
    CONNECTION_ENV_VALUE_MAX_CHARS, ConnectionId, ConnectionSecret, ConnectionVault, StoreError,
};
use serde::{Deserialize, Serialize};

/// What the sign-in's own entry says of the pieces.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Header {
    generation: u8,
    parts: u16,
    /// Signed in with the rights asked now, the right to send among a
    /// mailbox's. A header written before it has none:
    /// that sign-in is not used, and the user signs in once more.
    #[serde(default)]
    sends: bool,
}

/// The header of `id`'s sign-in, `None` when there is none.
fn header(vault: &dyn ConnectionVault, id: &ConnectionId) -> Result<Option<Header>, StoreError> {
    let Some(text) = vault.load(id, &ConnectionSecret::OAuth)? else {
        return Ok(None);
    };
    // serde's message is left out: it may quote the value.
    serde_json::from_str(&text)
        .map(Some)
        .map_err(|_quotes_the_value| StoreError::Read("the kept sign-in cannot be read".to_owned()))
}

/// The refresh token of `id`, `None` when it is not signed in with the rights
/// Jarvis asks now.
pub(super) fn load(
    vault: &dyn ConnectionVault,
    id: &ConnectionId,
) -> Result<Option<String>, StoreError> {
    let Some(Header {
        generation,
        parts,
        sends: true,
    }) = header(vault, id)?
    else {
        return Ok(None);
    };
    let mut token = String::new();
    for index in 0..parts {
        let part = vault.load(id, &ConnectionSecret::OAuthPart { generation, index })?;
        let Some(part) = part else {
            return Err(StoreError::Read(
                "a piece of the sign-in is missing".to_owned(),
            ));
        };
        token.push_str(&part);
    }
    Ok(Some(token))
}

/// Keeps `token`, a sign-in with the rights Jarvis asks now or its refresh, as
/// `id`'s refresh token, in place of the previous one.
pub(super) fn save(
    vault: &dyn ConnectionVault,
    id: &ConnectionId,
    token: &str,
) -> Result<(), StoreError> {
    // A header that does not parse is replaced. A store that cannot be read is
    // not: the generation in use would be unknown, and could be erased.
    let previous = vault
        .load(id, &ConnectionSecret::OAuth)?
        .and_then(|text| serde_json::from_str::<Header>(&text).ok());
    let generation = previous.map_or(0, |previous| u8::from(previous.generation == 0));
    clear_generation(vault, id, generation)?;
    let mut parts = 0;
    for (index, part) in (0..).zip(pieces(token)) {
        vault.save(id, &ConnectionSecret::OAuthPart { generation, index }, part)?;
        parts = index + 1;
    }
    let header = Header {
        generation,
        parts,
        sends: true,
    };
    let text = serde_json::to_string(&header).map_err(|err| StoreError::Write(err.to_string()))?;
    vault.save(id, &ConnectionSecret::OAuth, &text)?;
    match previous {
        Some(previous) if previous.generation != generation => {
            clear_generation(vault, id, previous.generation)
        }
        _ => Ok(()),
    }
}

/// Erases all that is kept of `id`'s sign-in, pieces a stop left included.
pub(super) fn clear(vault: &dyn ConnectionVault, id: &ConnectionId) -> Result<(), StoreError> {
    // The header first: without it nothing is read back.
    vault.clear(id, &ConnectionSecret::OAuth)?;
    clear_generation(vault, id, 0)?;
    clear_generation(vault, id, 1)
}

/// Erases the pieces of `generation`, the last first, so that a stop leaves
/// no hole that would hide the ones after it.
fn clear_generation(
    vault: &dyn ConnectionVault,
    id: &ConnectionId,
    generation: u8,
) -> Result<(), StoreError> {
    let mut kept = 0;
    while kept < u16::MAX {
        let part = ConnectionSecret::OAuthPart {
            generation,
            index: kept,
        };
        if vault.load(id, &part)?.is_none() {
            break;
        }
        kept += 1;
    }
    for index in (0..kept).rev() {
        vault.clear(id, &ConnectionSecret::OAuthPart { generation, index })?;
    }
    Ok(())
}

/// `token` cut where one more character would pass what the store keeps.
fn pieces(token: &str) -> impl Iterator<Item = &str> {
    let mut rest = token;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let mut units = 0;
        let end = rest
            .char_indices()
            .find(|(_, c)| {
                units += c.len_utf16();
                units > CONNECTION_ENV_VALUE_MAX_CHARS
            })
            .map_or(rest.len(), |(at, _)| at);
        let (piece, left) = rest.split_at(end);
        rest = left;
        Some(piece)
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicBool, Ordering};

    use parking_lot::Mutex;

    use super::*;

    /// A store that refuses a value longer than Windows keeps.
    #[derive(Default)]
    struct Vault(Mutex<HashMap<ConnectionSecret, String>>, AtomicBool);

    impl ConnectionVault for Vault {
        fn load(
            &self,
            _id: &ConnectionId,
            secret: &ConnectionSecret,
        ) -> Result<Option<String>, StoreError> {
            if self.1.load(Ordering::Relaxed) && *secret == ConnectionSecret::OAuth {
                return Err(StoreError::Read("locked".to_owned()));
            }
            Ok(self.0.lock().get(secret).cloned())
        }

        fn save(
            &self,
            _id: &ConnectionId,
            secret: &ConnectionSecret,
            value: &str,
        ) -> Result<(), StoreError> {
            if value.encode_utf16().count() > CONNECTION_ENV_VALUE_MAX_CHARS {
                return Err(StoreError::Write("too long".to_owned()));
            }
            self.0.lock().insert(secret.clone(), value.to_owned());
            Ok(())
        }

        fn clear(&self, _id: &ConnectionId, secret: &ConnectionSecret) -> Result<(), StoreError> {
            self.0.lock().remove(secret);
            Ok(())
        }
    }

    #[test]
    fn a_long_token_is_kept_in_pieces_and_replaced_without_a_leftover() {
        let vault = Vault::default();
        let id = ConnectionId::new("c1");
        let long = "a".repeat(CONNECTION_ENV_VALUE_MAX_CHARS * 2 + 1);
        save(&vault, &id, &long).unwrap();
        assert_eq!(load(&vault, &id).unwrap(), Some(long));
        // The header and three pieces.
        assert_eq!(vault.0.lock().len(), 4);

        save(&vault, &id, "short").unwrap();
        assert_eq!(load(&vault, &id).unwrap().as_deref(), Some("short"));
        assert_eq!(vault.0.lock().len(), 2);

        clear(&vault, &id).unwrap();
        assert_eq!(load(&vault, &id).unwrap(), None);
        assert!(vault.0.lock().is_empty());
    }

    #[test]
    fn pieces_a_stopped_writing_left_are_never_read_and_are_erased() {
        let vault = Vault::default();
        let id = ConnectionId::new("c1");
        save(&vault, &id, "kept").unwrap();
        for index in 0..3 {
            let part = ConnectionSecret::OAuthPart {
                generation: 1,
                index,
            };
            vault.save(&id, &part, "stale").unwrap();
        }
        assert_eq!(load(&vault, &id).unwrap().as_deref(), Some("kept"));
        save(&vault, &id, "newer").unwrap();
        assert_eq!(load(&vault, &id).unwrap().as_deref(), Some("newer"));
        assert_eq!(vault.0.lock().len(), 2);
    }

    #[test]
    fn a_header_that_cannot_be_read_is_an_error_until_it_is_replaced_or_erased() {
        let vault = Vault::default();
        let id = ConnectionId::new("c1");
        vault
            .save(&id, &ConnectionSecret::OAuth, "secret-token")
            .unwrap();
        let error = load(&vault, &id).unwrap_err();
        assert!(!error.to_string().contains("secret-token"), "{error}");
        save(&vault, &id, "new").unwrap();
        assert_eq!(load(&vault, &id).unwrap().as_deref(), Some("new"));
    }

    #[test]
    fn a_store_that_cannot_be_read_is_not_written_over() {
        let vault = Vault::default();
        let id = ConnectionId::new("c1");
        save(&vault, &id, "kept").unwrap();
        vault.1.store(true, Ordering::Relaxed);
        assert!(save(&vault, &id, "newer").is_err());
        vault.1.store(false, Ordering::Relaxed);
        assert_eq!(load(&vault, &id).unwrap().as_deref(), Some("kept"));
    }

    #[test]
    fn a_sign_in_kept_without_the_right_to_send_is_not_used_until_replaced() {
        let vault = Vault::default();
        let id = ConnectionId::new("c1");
        let part = ConnectionSecret::OAuthPart {
            generation: 0,
            index: 0,
        };
        vault.save(&id, &part, "old").unwrap();
        vault
            .save(
                &id,
                &ConnectionSecret::OAuth,
                r#"{"generation":0,"parts":1}"#,
            )
            .unwrap();
        assert_eq!(load(&vault, &id).unwrap(), None);
        save(&vault, &id, "new").unwrap();
        assert_eq!(load(&vault, &id).unwrap().as_deref(), Some("new"));
        assert_eq!(vault.0.lock().len(), 2);
    }

    #[test]
    fn a_character_of_two_units_is_never_cut() {
        let token = "😀".repeat(CONNECTION_ENV_VALUE_MAX_CHARS);
        let cut: Vec<&str> = pieces(&token).collect();
        assert_eq!(cut.len(), 2);
        assert_eq!(cut.concat(), token);
    }
}
