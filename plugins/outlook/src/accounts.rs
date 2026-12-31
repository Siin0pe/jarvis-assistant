//! Reads the short token of one declared account from the core's `_meta`.

use jarvis_protocol::MCP_META_ACCOUNTS;
use rmcp::model::MetaObject;
use serde_json::Value;

/// The short token of `account`, `None` when it is not linked.
pub(crate) fn token(meta: &MetaObject, account: &str) -> Option<String> {
    meta.get(MCP_META_ACCOUNTS)
        .and_then(Value::as_object)
        .and_then(|accounts| accounts.get(account))
        .and_then(Value::as_str)
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Map, json};

    #[test]
    fn reads_the_short_token_of_the_named_account_only() {
        let mut map = Map::new();
        map.insert(
            MCP_META_ACCOUNTS.to_owned(),
            json!({ "outlook": "mail-token", "outlook_calendar": "calendar-token" }),
        );
        let meta = MetaObject(map);
        assert_eq!(token(&meta, "outlook").as_deref(), Some("mail-token"));
        assert_eq!(
            token(&meta, "outlook_calendar").as_deref(),
            Some("calendar-token")
        );
        assert_eq!(token(&meta, "another"), None);
    }
}
