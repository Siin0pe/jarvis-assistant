//! The short id the model reads of each mail, in place of Graph's: only
//! letters and digits, short enough to be given again in a later turn
//! (ADR-0180), where a Graph id is long and may end in « = ».

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};

use parking_lot::Mutex;

/// The mails a session has listed, by the id given for each.
#[derive(Default)]
pub(super) struct Aliases(Mutex<HashMap<String, String>>);

impl Aliases {
    /// The id to give for the mail Graph names `graph_id`. The same mail has
    /// the same one in every session, so an earlier id never names another.
    pub(super) fn of(&self, graph_id: &str) -> String {
        let mut hasher = DefaultHasher::new();
        graph_id.hash(&mut hasher);
        let alias = format!("m{:016x}", hasher.finish());
        // Both are copied: the table owns what it keeps.
        self.0.lock().insert(alias.clone(), graph_id.to_owned());
        alias
    }

    /// Graph's id of the mail given as `alias`, `None` when this session has
    /// not listed it.
    pub(super) fn graph_id(&self, alias: &str) -> Option<String> {
        self.0.lock().get(alias).cloned()
    }
}
