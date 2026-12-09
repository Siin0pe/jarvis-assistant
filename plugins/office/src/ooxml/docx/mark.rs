//! The date and the identifier every tracked change carries.

use quick_xml::escape::escape;

use crate::ooxml::xml::Element;

/// The author Word shows for every change the plugin makes.
pub(crate) const AUTHOR: &str = "Jarvis";

/// The date and the next id of a document's tracked changes.
pub(crate) struct Mark {
    date: String,
    next_id: u32,
}

impl Mark {
    #[must_use]
    pub(crate) fn new(date: &str, next_id: u32) -> Self {
        Self {
            date: date.to_owned(),
            next_id,
        }
    }

    /// The next unused id.
    #[must_use]
    pub(crate) fn take_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        id
    }

    /// A `w:ins`, `w:del` or `w:rPrChange` element with its id, author and date.
    #[must_use]
    pub(crate) fn revision(&mut self, name: &str) -> Element {
        let mut element = Element::new(name);
        element.set_attr("w:id", &self.take_id().to_string());
        element.set_attr("w:author", AUTHOR);
        element.set_attr("w:date", &escape(self.date.as_str()));
        element
    }
}
