//! Edits a TOML document in place: a key, the fields of a table, or the
//! elements of an array, each keeps the comments and the layout the user
//! wrote around it (ADR-0246). A leaf: it knows `toml` and
//! `toml_edit`, nothing of Jarvis.

use toml_edit::{Array, InlineTable, Item, Table, TableLike, Value};

/// Writes each of `keys` into `table` as `next` holds it: inserted or
/// replaced when `next` has it, removed when it does not (an `Option` set
/// to `None` is left out by the serializer, and reads back as `None`).
pub(crate) fn write_keys<'a>(
    table: &mut dyn TableLike,
    next: &toml::Table,
    keys: impl IntoIterator<Item = &'a str>,
) {
    for key in keys {
        // A table the file holds already (`[settings.voices]`) is edited
        // key by key: its comments and its layout stay.
        if let Some(toml::Value::Table(inner)) = next.get(key)
            && let Some(existing) = table
                .get_mut(key)
                .and_then(toml_edit::Item::as_table_like_mut)
        {
            // Copies: `existing` is edited below while its keys are walked.
            let mut inner_keys: Vec<String> = existing
                .iter()
                .map(|(inner_key, _)| inner_key.to_owned())
                .chain(inner.keys().cloned())
                .collect();
            inner_keys.sort_unstable();
            inner_keys.dedup();
            write_keys(existing, inner, inner_keys.iter().map(String::as_str));
            continue;
        }
        match next.get(key) {
            Some(value) => set_value(table, key, edit_value(value)),
            None => {
                table.remove(key);
            }
        }
    }
}

/// Writes `value` under `key`, replacing it in place when the key already
/// holds a value: the comment above the key, and the whitespace around the
/// value, stay.
pub(crate) fn set_value(table: &mut dyn TableLike, key: &str, value: Value) {
    match table.get_mut(key).and_then(Item::as_value_mut) {
        Some(old) => replace_value(old, &value),
        None => {
            table.insert(key, Item::Value(value));
        }
    }
}

/// Replaces `old` with `next`, keeping `old`'s decor: the comment written
/// above the value and the whitespace around it.
pub(crate) fn replace_value(old: &mut Value, next: &Value) {
    let decor = std::mem::take(old.decor_mut());
    // A copy: the permissions' merge lends the new value.
    *old = next.clone();
    *old.decor_mut() = decor;
}

/// The keys whose value differs between `before` and `after`, in either.
pub(crate) fn changed_keys<'a>(before: &'a toml::Table, after: &'a toml::Table) -> Vec<&'a str> {
    let mut keys: Vec<&str> = before
        .keys()
        .chain(after.keys())
        .map(String::as_str)
        .filter(|key| before.get(*key) != after.get(*key))
        .collect();
    keys.sort_unstable();
    keys.dedup();
    keys
}

/// `value` as `toml_edit` writes it; a table becomes an inline table, so a
/// key stays one line under its own table.
fn edit_value(value: &toml::Value) -> Value {
    match value {
        toml::Value::String(text) => Value::from(text.as_str()),
        toml::Value::Integer(number) => Value::from(*number),
        toml::Value::Float(number) => Value::from(*number),
        toml::Value::Boolean(flag) => Value::from(*flag),
        toml::Value::Datetime(time) => Value::from(time.to_string()),
        toml::Value::Array(items) => Value::Array(items.iter().map(edit_value).collect::<Array>()),
        toml::Value::Table(table) => Value::InlineTable(
            table
                .iter()
                .map(|(key, value)| (key.as_str(), edit_value(value)))
                .collect::<InlineTable>(),
        ),
    }
}

/// The table `key` of `parent`, created when missing: inline in an inline
/// table, else a standard one, implicit so that it gets a header only once
/// it holds a value. `None` when `parent` is no table, which `Config::load`,
/// run first, refuses.
pub(crate) fn table_in<'a>(parent: &'a mut Item, key: &str) -> Option<&'a mut Item> {
    let new = if parent.is_inline_table() {
        Item::Value(InlineTable::new().into())
    } else {
        let mut table = Table::new();
        table.set_implicit(true);
        Item::Table(table)
    };
    Some(parent.as_table_like_mut()?.entry(key).or_insert(new))
}

#[cfg(test)]
mod tests {
    use super::{Value, changed_keys, set_value, write_keys};
    use toml_edit::DocumentMut;

    fn table(text: &str) -> toml::Table {
        text.parse().unwrap()
    }

    #[test]
    fn only_the_changed_keys_are_listed() {
        let before = table("a = 1\nb = 2\nc = { x = 1 }\nd = 4\n");
        let after = table("a = 1\nb = 3\nc = { x = 2 }\ne = 5\n");
        assert_eq!(changed_keys(&before, &after), ["b", "c", "d", "e"]);
    }

    #[test]
    fn writes_replaces_and_removes_keeping_the_comments() {
        let mut document: DocumentMut = "# head\n[t]\n# about a\na = 1\nb = 2\n# about c\nc = 3\n"
            .parse()
            .unwrap();
        let next = table("a = 10\nd = { fr = \"x\" }\n");
        let section = document["t"].as_table_like_mut().unwrap();
        write_keys(section, &next, ["a", "c", "d"]);
        assert_eq!(
            document.to_string(),
            "# head\n[t]\n# about a\na = 10\nb = 2\nd = { fr = \"x\" }\n"
        );
    }

    #[test]
    fn a_table_of_the_file_is_edited_key_by_key() {
        let mut document: DocumentMut =
            "[t]\na = 1\n\n[t.voices]\n# my French voice\nfr = \"a\"\nen = \"b\"\n"
                .parse()
                .unwrap();
        let next = table("a = 1\nvoices = { fr = \"c\" }\n");
        let section = document["t"].as_table_like_mut().unwrap();
        write_keys(section, &next, ["voices"]);
        assert_eq!(
            document.to_string(),
            "[t]\na = 1\n\n[t.voices]\n# my French voice\nfr = \"c\"\n"
        );
    }

    #[test]
    fn a_value_set_in_place_keeps_the_comment_above_it() {
        let mut document: DocumentMut = "# a\na = 1 # mine\nb = 2\n".parse().unwrap();
        set_value(document.as_table_mut(), "a", Value::from(3));
        assert_eq!(document.to_string(), "# a\na = 3 # mine\nb = 2\n");
    }
}
