//! The plugin's record: the user's mail templates, kept in
//! `mail-templates.json` (`book/file.rs`).

use crate::error::TemplatesError;
use crate::template::{MAX_TEMPLATES, Template};

mod file;

/// The templates, in the order the user added them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Book {
    pub(crate) templates: Vec<Template>,
}

impl Book {
    /// Adds `template`.
    ///
    /// # Errors
    ///
    /// [`TemplatesError::Invalid`] when the templates are full or one has the
    /// same name.
    pub(crate) fn add(&mut self, template: Template) -> Result<&Template, TemplatesError> {
        if self.templates.len() >= MAX_TEMPLATES {
            return Err(TemplatesError::Invalid(format!(
                "{MAX_TEMPLATES} templates are kept at most: remove one first"
            )));
        }
        if self
            .templates
            .iter()
            .any(|known| known.is_named(&template.name))
        {
            return Err(TemplatesError::Invalid(format!(
                "a template is already named « {} »",
                template.name
            )));
        }
        self.templates.push(template);
        Ok(&self.templates[self.templates.len() - 1])
    }

    /// Puts `template` in the place of the one `name` calls, under its own
    /// name, which may be a new one.
    ///
    /// # Errors
    ///
    /// [`TemplatesError::Invalid`] when no template has that name, or
    /// another one has the new name.
    pub(crate) fn replace(
        &mut self,
        name: &str,
        template: Template,
    ) -> Result<&Template, TemplatesError> {
        let index = self
            .templates
            .iter()
            .position(|known| known.is_named(name))
            .ok_or_else(|| self.unknown(name))?;
        if self
            .templates
            .iter()
            .enumerate()
            .any(|(at, known)| at != index && known.is_named(&template.name))
        {
            return Err(TemplatesError::Invalid(format!(
                "a template is already named « {} »",
                template.name
            )));
        }
        self.templates[index] = template;
        Ok(&self.templates[index])
    }

    /// Removes the template `name` calls.
    ///
    /// # Errors
    ///
    /// [`TemplatesError::Invalid`] when no template has that name.
    pub(crate) fn remove(&mut self, name: &str) -> Result<Template, TemplatesError> {
        let index = self
            .templates
            .iter()
            .position(|template| template.is_named(name))
            .ok_or_else(|| self.unknown(name))?;
        Ok(self.templates.remove(index))
    }

    /// The template `name` calls.
    ///
    /// # Errors
    ///
    /// [`TemplatesError::Invalid`] when no template has that name, with the
    /// names there are.
    pub(crate) fn template(&self, name: &str) -> Result<&Template, TemplatesError> {
        self.templates
            .iter()
            .find(|template| template.is_named(name))
            .ok_or_else(|| self.unknown(name))
    }

    fn unknown(&self, name: &str) -> TemplatesError {
        if self.templates.is_empty() {
            return TemplatesError::Invalid(format!(
                "no template is named « {} »: the user has no mail template yet",
                name.trim()
            ));
        }
        let names: Vec<&str> = self
            .templates
            .iter()
            .map(|template| template.name.as_str())
            .collect();
        TemplatesError::Invalid(format!(
            "no template is named « {} »; the templates: {}",
            name.trim(),
            names.join(", ")
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::{Book, MAX_TEMPLATES, Template};

    fn template(name: &str) -> Template {
        Template::new(name, "s", "b".to_owned()).unwrap()
    }

    #[test]
    fn templates_are_bounded_named_once_and_removed_by_name() {
        let mut book = Book::default();
        book.add(template("Relance")).unwrap();
        assert!(book.add(template("relance")).is_err());
        for n in 1..MAX_TEMPLATES {
            book.add(template(&format!("Modèle {n}"))).unwrap();
        }
        assert!(book.add(template("Encore")).is_err());
        assert_eq!(book.template("modèle 3").unwrap().name, "Modèle 3");
        assert_eq!(book.remove("Modèle 3").unwrap().name, "Modèle 3");
        let unknown = book.template("Modèle 3").unwrap_err().to_string();
        assert!(
            unknown.contains("the templates: Relance, Modèle 1"),
            "{unknown}"
        );
        assert!(book.remove("Modèle 3").is_err());
    }

    #[test]
    fn a_template_is_replaced_in_its_place_under_a_name_no_other_has() {
        let mut book = Book::default();
        book.add(template("Relance")).unwrap();
        book.add(template("Merci")).unwrap();
        let renamed = Template::new("Relance devis", "s2", "b2".to_owned()).unwrap();
        assert_eq!(
            book.replace("relance", renamed).unwrap().name,
            "Relance devis"
        );
        assert_eq!(book.templates[0].body, "b2");
        // The same name in another case is the template itself.
        book.replace("Merci", template("MERCI")).unwrap();
        assert_eq!(book.templates[1].name, "MERCI");
        assert!(book.replace("Merci", template("relance devis")).is_err());
        assert!(book.replace("Facture", template("Facture")).is_err());
        assert_eq!(book.templates.len(), 2);
    }
}
