//! A mail template: a subject and a text the user keeps, with fields written
//! in braces, `{prénom}`, that a fill replaces with their values.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::TemplatesError;

/// The most templates kept.
pub const MAX_TEMPLATES: usize = 20;
/// The longest template name, in characters.
pub(crate) const NAME_MAX_CHARS: usize = 80;
/// The longest template text, subject and body together, in characters.
pub(crate) const TEXT_MAX_CHARS: usize = 4000;
/// The longest field name, in characters: longer text in braces is not a
/// field and stays as written.
pub(crate) const FIELD_MAX_CHARS: usize = 40;

/// A template, as the user wrote it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Template {
    /// The name the user gives it, « relance devis »: how the user and the
    /// model call it, unique whatever the case.
    pub(crate) name: String,
    /// The subject, with its fields; empty when the user gave none.
    pub(crate) subject: String,
    /// The text, with its fields.
    pub(crate) body: String,
}

/// What a fill gives.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Filled {
    /// Every field had a value: the subject and the text to send.
    Mail {
        /// The subject, its fields replaced.
        subject: String,
        /// The text, its fields replaced.
        body: String,
    },
    /// The fields still without a value, in the order they appear.
    Missing(Vec<String>),
}

impl Template {
    /// A template checked for its bounds.
    ///
    /// # Errors
    ///
    /// [`TemplatesError::Invalid`] when the name or the text is empty or too
    /// long, or the subject holds a line break.
    pub(crate) fn new(name: &str, subject: &str, body: String) -> Result<Self, TemplatesError> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > NAME_MAX_CHARS {
            return Err(TemplatesError::Invalid(format!(
                "a template's name holds 1 to {NAME_MAX_CHARS} characters"
            )));
        }
        let subject = subject.trim();
        if subject.contains(['\r', '\n']) {
            return Err(TemplatesError::Invalid(
                "a template's subject holds one line".to_owned(),
            ));
        }
        if body.trim().is_empty() {
            return Err(TemplatesError::Invalid(
                "a template's text is empty".to_owned(),
            ));
        }
        if subject.chars().count() + body.chars().count() > TEXT_MAX_CHARS {
            return Err(TemplatesError::Invalid(format!(
                "a template holds {TEXT_MAX_CHARS} characters at most, subject and text together"
            )));
        }
        Ok(Self {
            // Copies: trimmed slices of what the caller lent.
            name: name.to_owned(),
            subject: subject.to_owned(),
            body,
        })
    }

    /// Whether `name` calls this template, whatever the case and the spaces
    /// around it.
    pub(crate) fn is_named(&self, name: &str) -> bool {
        self.name.to_lowercase() == name.trim().to_lowercase()
    }

    /// Its fields, each once, in the order they first appear, subject
    /// first.
    pub(crate) fn fields(&self) -> Vec<String> {
        let mut fields: Vec<String> = Vec::new();
        for text in [&self.subject, &self.body] {
            for field in placeholders(text) {
                if !fields.iter().any(|known| known == field) {
                    fields.push(field.to_owned());
                }
            }
        }
        fields
    }

    /// Its subject and text with each field replaced by its value, or the
    /// fields with no value; a blank value counts as none.
    ///
    /// # Errors
    ///
    /// [`TemplatesError::Invalid`] naming the values given for no field,
    /// with the template's fields.
    pub(crate) fn fill(&self, values: &BTreeMap<String, String>) -> Result<Filled, TemplatesError> {
        let fields = self.fields();
        let unknown: Vec<&str> = values
            .keys()
            .filter(|key| !fields.contains(key))
            .map(String::as_str)
            .collect();
        if !unknown.is_empty() {
            let known = if fields.is_empty() {
                "it has no field".to_owned()
            } else {
                format!("its fields: {}", fields.join(", "))
            };
            return Err(TemplatesError::Invalid(format!(
                "the template « {} » has no field {}; {known}",
                self.name,
                unknown.join(", "),
            )));
        }
        let missing: Vec<String> = fields
            .into_iter()
            .filter(|field| {
                values
                    .get(field)
                    .is_none_or(|value| value.trim().is_empty())
            })
            .collect();
        if !missing.is_empty() {
            return Ok(Filled::Missing(missing));
        }
        Ok(Filled::Mail {
            subject: replace(&self.subject, values),
            body: replace(&self.body, values),
        })
    }
}

/// The field names of `text`, in order, repeats included.
fn placeholders(text: &str) -> impl Iterator<Item = &str> {
    Spans { rest: text }.filter_map(|span| match span {
        Span::Field(name) => Some(name),
        Span::Text(_) => None,
    })
}

/// `text` with each field replaced by its value in `values`.
fn replace(text: &str, values: &BTreeMap<String, String>) -> String {
    let mut filled = String::with_capacity(text.len());
    for span in (Spans { rest: text }) {
        match span {
            Span::Text(piece) => filled.push_str(piece),
            Span::Field(name) => {
                filled.push_str(values.get(name).map_or(name, |value| value.trim()));
            }
        }
    }
    filled
}

/// A piece of a template's text.
enum Span<'a> {
    /// Text as written, braces that hold no field included.
    Text(&'a str),
    /// A field's name, without its braces and spaces.
    Field(&'a str),
}

/// The pieces of a template's text, in order.
struct Spans<'a> {
    rest: &'a str,
}

impl<'a> Iterator for Spans<'a> {
    type Item = Span<'a>;

    fn next(&mut self) -> Option<Span<'a>> {
        if self.rest.is_empty() {
            return None;
        }
        let Some(open) = self.rest.find('{') else {
            let text = self.rest;
            self.rest = "";
            return Some(Span::Text(text));
        };
        if open > 0 {
            let (text, rest) = self.rest.split_at(open);
            self.rest = rest;
            return Some(Span::Text(text));
        }
        // `rest` starts with `{`.
        let inner_end = self.rest[1..].find(['{', '}', '\n']).map(|at| at + 1);
        if let Some(close) = inner_end.filter(|at| self.rest.as_bytes()[*at] == b'}') {
            let name = self.rest[1..close].trim();
            if !name.is_empty() && name.chars().count() <= FIELD_MAX_CHARS {
                self.rest = &self.rest[close + 1..];
                return Some(Span::Field(name));
            }
        }
        let (text, rest) = self.rest.split_at(1);
        self.rest = rest;
        Some(Span::Text(text))
    }
}

#[cfg(test)]
mod tests {
    use super::{BTreeMap, Filled, NAME_MAX_CHARS, TEXT_MAX_CHARS, Template};

    fn template(subject: &str, body: &str) -> Template {
        Template::new("Relance devis", subject, body.to_owned()).unwrap()
    }

    fn values(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }

    #[test]
    fn the_fields_are_read_once_in_order_subject_first() {
        let template = template(
            "Devis {numéro}",
            "Bonjour { prénom },\nle devis {numéro} du {date} attend. {} {pas\nun champ} {",
        );
        assert_eq!(template.fields(), ["numéro", "prénom", "date"]);
    }

    #[test]
    fn a_template_is_filled_when_every_field_has_a_value() {
        let template = template("Devis {numéro}", "Bonjour {prénom}, le devis {numéro}. {}");
        let filled = template
            .fill(&values(&[("prénom", " Paul "), ("numéro", "42")]))
            .unwrap();
        assert_eq!(
            filled,
            Filled::Mail {
                subject: "Devis 42".to_owned(),
                body: "Bonjour Paul, le devis 42. {}".to_owned(),
            }
        );
    }

    #[test]
    fn the_fields_without_a_value_are_named_in_order() {
        let template = template("Devis {numéro}", "Bonjour {prénom}, le {date}.");
        let filled = template
            .fill(&values(&[("prénom", "Paul"), ("date", " ")]))
            .unwrap();
        assert_eq!(
            filled,
            Filled::Missing(vec!["numéro".to_owned(), "date".to_owned()])
        );
    }

    #[test]
    fn a_value_for_no_field_is_refused_with_the_fields() {
        let template = template("Devis", "Bonjour {prénom}.");
        let unknown = template
            .fill(&values(&[("prénom", "Paul"), ("ville", "Lyon")]))
            .unwrap_err()
            .to_string();
        assert!(unknown.contains("no field ville"), "{unknown}");
        assert!(unknown.contains("its fields: prénom"), "{unknown}");
    }

    #[test]
    fn a_template_is_bounded_and_its_subject_is_one_line() {
        assert!(Template::new(" ", "s", "b".to_owned()).is_err());
        assert!(Template::new("n", "s", "  ".to_owned()).is_err());
        assert!(Template::new("n", "s\nBcc: x", "b".to_owned()).is_err());
        assert!(Template::new("n", "s", "x".repeat(TEXT_MAX_CHARS)).is_err());
        assert!(Template::new(&"n".repeat(NAME_MAX_CHARS + 1), "s", "b".to_owned()).is_err());
        assert!(Template::new("n", "", "b".to_owned()).is_ok());
    }

    #[test]
    fn a_template_is_called_by_its_name_whatever_the_case() {
        let template = template("s", "b");
        assert!(template.is_named(" relance DEVIS "));
        assert!(!template.is_named("relance"));
    }
}
