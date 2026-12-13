//! The plugin's own record: the user's sorting rules, written as sentences,
//! the latest sorts, each with the moves that put its mails back, and the
//! user's writing templates.
//! Kept in `mail.json` (`book/file.rs`).

use serde::{Deserialize, Serialize};

use crate::error::MailError;
use crate::template::{MAX_TEMPLATES, Template};

mod file;

/// The most rules kept.
pub(crate) const MAX_RULES: usize = 50;
/// The longest rule, in characters: the call rule's longest request.
pub(crate) const RULE_MAX_CHARS: usize = 400;
/// The sorts kept for `mail.undo`, the oldest dropped first.
pub(crate) const SORTS_KEPT: usize = 10;

/// A sorting rule, as the user said it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Rule {
    /// Its id, for `mail.rule_remove`.
    pub(crate) id: String,
    /// The sentence.
    pub(crate) text: String,
}

/// A mail a sort moved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Moved {
    /// Its `Message-ID`, which finds it again in `to`.
    pub(crate) message_id: String,
    /// The folder it came from.
    pub(crate) from: String,
    /// The folder it went to.
    pub(crate) to: String,
    /// Its subject, to say what was put back.
    pub(crate) subject: String,
}

/// One `mail.sort` call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Sort {
    /// Its id, for `mail.undo`.
    pub(crate) id: String,
    /// The mails it moved and not yet put back.
    pub(crate) moves: Vec<Moved>,
}

/// The rules, the latest sorts and the templates.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Book {
    #[serde(default)]
    pub(crate) rules: Vec<Rule>,
    #[serde(default)]
    pub(crate) sorts: Vec<Sort>,
    #[serde(default)]
    pub(crate) templates: Vec<Template>,
}

impl Book {
    /// Adds a rule under `id`.
    ///
    /// # Errors
    ///
    /// [`MailError::Invalid`] when the text is empty or too long, or the
    /// rules are full.
    pub(crate) fn add_rule(&mut self, id: String, text: &str) -> Result<&Rule, MailError> {
        let text = text.trim();
        if text.is_empty() || text.chars().count() > RULE_MAX_CHARS {
            return Err(MailError::Invalid(format!(
                "a rule holds 1 to {RULE_MAX_CHARS} characters"
            )));
        }
        if self.rules.len() >= MAX_RULES {
            return Err(MailError::Invalid(format!(
                "{MAX_RULES} rules are kept at most: remove one first"
            )));
        }
        self.rules.push(Rule {
            id,
            text: text.to_owned(),
        });
        Ok(&self.rules[self.rules.len() - 1])
    }

    /// Removes the rule `id`.
    ///
    /// # Errors
    ///
    /// [`MailError::Invalid`] when no rule has it.
    pub(crate) fn remove_rule(&mut self, id: &str) -> Result<Rule, MailError> {
        let index = self
            .rules
            .iter()
            .position(|rule| rule.id == id)
            .ok_or_else(|| MailError::Invalid(format!("no rule has the id {id:?}")))?;
        Ok(self.rules.remove(index))
    }

    /// Adds `template`.
    ///
    /// # Errors
    ///
    /// [`MailError::Invalid`] when the templates are full or one has the
    /// same name.
    pub(crate) fn add_template(&mut self, template: Template) -> Result<&Template, MailError> {
        if self.templates.len() >= MAX_TEMPLATES {
            return Err(MailError::Invalid(format!(
                "{MAX_TEMPLATES} templates are kept at most: remove one first"
            )));
        }
        if self
            .templates
            .iter()
            .any(|known| known.name.to_lowercase() == template.name.to_lowercase())
        {
            return Err(MailError::Invalid(format!(
                "a template is already named « {} »",
                template.name
            )));
        }
        self.templates.push(template);
        Ok(&self.templates[self.templates.len() - 1])
    }

    /// Removes the template `id`.
    ///
    /// # Errors
    ///
    /// [`MailError::Invalid`] when no template has it.
    pub(crate) fn remove_template(&mut self, id: &str) -> Result<Template, MailError> {
        let index = self
            .templates
            .iter()
            .position(|template| template.id == id)
            .ok_or_else(|| MailError::Invalid(format!("no template has the id {id:?}")))?;
        Ok(self.templates.remove(index))
    }

    /// The template `id`.
    ///
    /// # Errors
    ///
    /// [`MailError::Invalid`] when no template has it.
    pub(crate) fn template(&self, id: &str) -> Result<&Template, MailError> {
        self.templates
            .iter()
            .find(|template| template.id == id)
            .ok_or_else(|| MailError::Invalid(format!("no template has the id {id:?}")))
    }

    /// Records a sort, dropping the oldest past [`SORTS_KEPT`]; a sort that
    /// moved nothing is not kept.
    pub(crate) fn record(&mut self, sort: Sort) {
        if sort.moves.is_empty() {
            return;
        }
        self.sorts.push(sort);
        let extra = self.sorts.len().saturating_sub(SORTS_KEPT);
        self.sorts.drain(..extra);
    }

    /// The sort `id`, or the latest when `None`.
    pub(crate) fn sort(&self, id: Option<&str>) -> Option<&Sort> {
        match id {
            Some(id) => self.sorts.iter().find(|sort| sort.id == id),
            None => self.sorts.last(),
        }
    }

    /// Keeps only the moves of sort `id` still to put back; a sort with
    /// none left goes.
    pub(crate) fn settle(&mut self, id: &str, left: Vec<Moved>) {
        if left.is_empty() {
            self.sorts.retain(|sort| sort.id != id);
        } else if let Some(sort) = self.sorts.iter_mut().find(|sort| sort.id == id) {
            sort.moves = left;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moved(id: &str) -> Moved {
        Moved {
            message_id: id.to_owned(),
            from: "INBOX".to_owned(),
            to: "Factures".to_owned(),
            subject: "s".to_owned(),
        }
    }

    #[test]
    fn rules_are_bounded_and_removed_by_id() {
        let mut book = Book::default();
        assert!(book.add_rule("r0".into(), "  ").is_err());
        assert!(
            book.add_rule("r0".into(), &"x".repeat(RULE_MAX_CHARS + 1))
                .is_err()
        );
        for n in 0..MAX_RULES {
            book.add_rule(format!("r{n}"), "Les factures vont dans Factures")
                .unwrap();
        }
        assert!(book.add_rule("full".into(), "encore").is_err());
        assert_eq!(book.remove_rule("r3").unwrap().id, "r3");
        assert!(book.remove_rule("r3").is_err());
    }

    #[test]
    fn templates_are_bounded_named_once_and_removed_by_id() {
        let mut book = Book::default();
        let template = |id: &str, name: &str| Template::new(id.into(), name, "s", "b").unwrap();
        book.add_template(template("t0", "Relance")).unwrap();
        assert!(book.add_template(template("t1", "relance")).is_err());
        for n in 1..MAX_TEMPLATES {
            book.add_template(template(&format!("t{n}"), &format!("Modèle {n}")))
                .unwrap();
        }
        assert!(book.add_template(template("full", "Encore")).is_err());
        assert_eq!(book.template("t3").unwrap().name, "Modèle 3");
        assert_eq!(book.remove_template("t3").unwrap().id, "t3");
        assert!(book.template("t3").is_err());
        assert!(book.remove_template("t3").is_err());
    }

    #[test]
    fn the_latest_sorts_are_kept_and_settled() {
        let mut book = Book::default();
        book.record(Sort {
            id: "empty".into(),
            moves: Vec::new(),
        });
        assert_eq!(book.sorts, []);
        for n in 0..=SORTS_KEPT {
            book.record(Sort {
                id: format!("s{n}"),
                moves: vec![moved("a"), moved("b")],
            });
        }
        assert_eq!(book.sorts.len(), SORTS_KEPT);
        assert_eq!(book.sorts[0].id, "s1");
        assert_eq!(book.sort(None).unwrap().id, format!("s{SORTS_KEPT}"));
        book.settle("s1", vec![moved("b")]);
        assert_eq!(book.sort(Some("s1")).unwrap().moves, vec![moved("b")]);
        book.settle("s1", Vec::new());
        assert!(book.sort(Some("s1")).is_none());
    }
}
