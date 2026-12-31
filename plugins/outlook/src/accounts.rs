//! Reads the short token of the linked account from the core's `_meta`.

use jarvis_protocol::MCP_META_ACCOUNTS;
use rmcp::model::MetaObject;
use serde_json::Value;

/// Two accounts that could serve the call are linked.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct TwoLinked;

/// The short token of the one linked account of `accounts`, `None` when none
/// is or its token could not be had. Two linked are refused, even when one
/// has no token: the call would read or send from an account the user did not
/// name.
pub(crate) fn token(meta: &MetaObject, accounts: [&str; 2]) -> Result<Option<String>, TwoLinked> {
    let Some(lent) = meta.get(MCP_META_ACCOUNTS).and_then(Value::as_object) else {
        return Ok(None);
    };
    let mut linked = accounts.iter().filter_map(|account| lent.get(*account));
    let first = linked.next();
    if linked.next().is_some() {
        return Err(TwoLinked);
    }
    Ok(first.and_then(Value::as_str).map(str::to_owned))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Map, Value, json};

    fn meta(lent: Value) -> MetaObject {
        let mut map = Map::new();
        map.insert(MCP_META_ACCOUNTS.to_owned(), lent);
        MetaObject(map)
    }

    #[test]
    fn reads_the_short_token_of_the_one_linked_account() {
        let lent = meta(json!({ "outlook": "mail", "outlook_work_calendar": "work" }));
        assert_eq!(
            token(&lent, ["outlook", "outlook_work"]),
            Ok(Some("mail".to_owned()))
        );
        assert_eq!(
            token(&lent, ["outlook_calendar", "outlook_work_calendar"]),
            Ok(Some("work".to_owned()))
        );
        assert_eq!(token(&lent, ["another", "one_more"]), Ok(None));
    }

    #[test]
    fn two_linked_accounts_of_one_kind_are_refused() {
        let lent = meta(json!({ "outlook": "personal", "outlook_work": "work" }));
        assert_eq!(token(&lent, ["outlook", "outlook_work"]), Err(TwoLinked));
        let failed = meta(json!({ "outlook": "personal", "outlook_work": null }));
        assert_eq!(token(&failed, ["outlook", "outlook_work"]), Err(TwoLinked));
    }
}
