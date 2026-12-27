//! A key that may hold `null` but not be left out. serde reads a missing
//! `Option` field as `None`, which would let a command reset or choose
//! something by saying nothing.

use serde::{Deserialize, Deserializer};

/// For `#[serde(deserialize_with)]`: serde then refuses a missing key.
/// `build.rs` requires it on every `Option` a command carries.
pub(crate) fn option<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::deserialize(deserializer)
}
