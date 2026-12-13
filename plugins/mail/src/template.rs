//! A writing template: a subject and a text the user keeps, with fields
//! written in braces, `{prénom}`, that a draft fills in.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::MailError;

/// The most templates kept.
pub(crate) const MAX_TEMPLATES: usize = 20;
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
    /// Its id, for `mail.draft` and `mail.template_remove`.
    pub(crate) id: String,
    /// The name the user gives it, « relance devis ».
    pub(crate) name: String,
    /// The subject, with its fields.
    pub(crate) subject: String,
    /// The text, with its fields.
    pub(crate) body: String,
}

impl Template {
    /// A template checked for its bounds.
    ///
    /// # Errors
    ///
    /// [`MailError::Invalid`] when the name or the text is empty or too
    /// long.
    pub(crate) fn new(
        id: String,
        name: &str,
        subject: &str,
        body: &str,
    ) -> Result<Self, MailError> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > NAME_MAX_CHARS {
            return Err(MailError::Invalid(format!(
                "a template's name holds 1 to {NAME_MAX_CHARS} characters"
            )));
        }
        if body.trim().is_empty() {
            return Err(MailError::Invalid("a template's text is empty".to_owned()));
        }
        if subject.chars().count() + body.chars().count() > TEXT_MAX_CHARS {
            return Err(MailError::Invalid(format!(
                "a template holds {TEXT_MAX_CHARS} characters at most, subject and text together"
            )));
        }
        Ok(Self {
            id,
            name: name.to_owned(),
            subject: subject.trim().to_owned(),
            body: body.to_owned(),
        })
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

    /// Its subject and text with each field replaced by its value.
    ///
    /// # Errors
    ///
    /// [`MailError::Invalid`] naming the fields with no value, or the
    /// values given for no field.
    pub(crate) fn fill(
        &self,
        values: &BTreeMap<String, String>,
    ) -> Result<(String, String), MailError> {
        let fields = self.fields();
        let missing: Vec<&str> = fields
            .iter()
            .filter(|field| {
                values
                    .get(*field)
                    .is_none_or(|value| value.trim().is_empty())
            })
            .map(String::as_str)
            .collect();
        if !missing.is_empty() {
            return Err(MailError::Invalid(format!(
                "the template « {} » needs a value for: {}",
                self.name,
                missing.join(", ")
            )));
        }
        let unknown: Vec<&str> = values
            .keys()
            .filter(|key| !fields.contains(key))
            .map(String::as_str)
            .collect();
        if !unknown.is_empty() {
            return Err(MailError::Invalid(format!(
                "the template « {} » has no field {}; its fields: {}",
                self.name,
                unknown.join(", "),
                fields.join(", ")
            )));
        }
        Ok((replace(&self.subject, values), replace(&self.body, values)))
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
    use super::*;

    fn template(subject: &str, body: &str) -> Template {
        Template::new("t1".into(), "Relance devis", subject, body).unwrap()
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
        let (subject, body) = template
            .fill(&values(&[("prénom", " Paul "), ("numéro", "42")]))
            .unwrap();
        assert_eq!(subject, "Devis 42");
        assert_eq!(body, "Bonjour Paul, le devis 42. {}");
    }

    #[test]
    fn a_missing_or_unknown_field_is_named() {
        let template = template("Devis", "Bonjour {prénom}, le {date}.");
        let missing = template
            .fill(&values(&[("prénom", "Paul"), ("date", " ")]))
            .unwrap_err()
            .to_string();
        assert!(missing.contains("needs a value for: date"), "{missing}");
        let unknown = template
            .fill(&values(&[
                ("prénom", "Paul"),
                ("date", "lundi"),
                ("ville", "Lyon"),
            ]))
            .unwrap_err()
            .to_string();
        assert!(unknown.contains("no field ville"), "{unknown}");
    }

    #[test]
    fn a_template_is_bounded() {
        assert!(Template::new("t".into(), " ", "s", "b").is_err());
        assert!(Template::new("t".into(), "n", "s", "  ").is_err());
        assert!(Template::new("t".into(), "n", "s", &"x".repeat(TEXT_MAX_CHARS)).is_err());
        assert!(Template::new("t".into(), &"n".repeat(NAME_MAX_CHARS + 1), "s", "b").is_err());
    }
}
