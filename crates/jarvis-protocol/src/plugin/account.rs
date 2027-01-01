//! The accounts a plugin declares (`[[accounts]]`, primitive Compte): the
//! public OAuth client, its addresses and the scopes it asks. The core does
//! the sign-in and keeps the long token; the plugin receives a short token
//! per call.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::interface::english_or_table;
use crate::connection::ConnectionUrl;
use crate::ids::AccountId;
use crate::tool::Localized;

/// One account a plugin needs: a public client with PKCE, its authorization
/// and token addresses, and the scopes it asks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct AccountDecl {
    /// Identifier within the plugin, `[a-z0-9_-]`.
    pub id: AccountId,
    /// Name shown in Connexions, in each language; a manifest may write one
    /// English string.
    #[serde(deserialize_with = "english_or_table")]
    pub name: Localized,
    /// What the user reads of the account before linking it: what it opens
    /// and what it requires, in each language.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub summary: Option<Localized>,
    /// The authorization endpoint of the service.
    pub authorization_url: ConnectionUrl,
    /// The token endpoint of the service.
    pub token_url: ConnectionUrl,
    /// The public client id registered by the service; no secret.
    pub client_id: String,
    /// Extra parameters of the sign-in page, as `access_type = "offline"`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub authorization_parameters: BTreeMap<String, String>,
    /// The scopes asked; the core lends no other.
    pub scopes: Vec<String>,
}
