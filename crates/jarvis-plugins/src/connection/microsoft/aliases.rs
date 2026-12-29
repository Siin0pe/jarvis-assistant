//! The short id the model reads of each Outlook object (mail or event), in
//! place of Graph's: only letters and digits, short enough to be given again
//! in a later turn (ADR-0180), where a Graph id is long and may end in « = ».

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};

use parking_lot::Mutex;

/// The objects a session has listed, by the id given for each.
pub(super) struct Aliases {
    prefix: char,
    ids: Mutex<HashMap<String, String>>,
}

impl Default for Aliases {
    fn default() -> Self {
        Self::new('m')
    }
}

impl Aliases {
    /// An empty table whose short ids start with `prefix`.
    pub(super) fn new(prefix: char) -> Self {
        Self {
            prefix,
            ids: Mutex::default(),
        }
    }

    /// The id to give for the object Graph names `graph_id`. The same object
    /// has the same one in every session, so an earlier id never names another.
    pub(super) fn of(&self, graph_id: &str) -> String {
        let mut hasher = DefaultHasher::new();
        graph_id.hash(&mut hasher);
        let alias = format!("{}{:016x}", self.prefix, hasher.finish());
        // Both are copied: the table owns what it keeps.
        self.ids.lock().insert(alias.clone(), graph_id.to_owned());
        alias
    }

    /// Graph's id of the object given as `alias`, `None` when this session has
    /// not listed it.
    pub(super) fn graph_id(&self, alias: &str) -> Option<String> {
        self.ids.lock().get(alias).cloned()
    }
}
