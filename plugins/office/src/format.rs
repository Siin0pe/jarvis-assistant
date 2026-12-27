//! The formatting one `docx.edit` applies to the text it finds.

use serde::Deserialize;

use crate::error::OfficeError;

/// The formatting a `format` action applies to each occurrence of its text.
///
/// Every field is optional, but at least one must be given: an empty format
/// would change nothing while reporting a change.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct Format {
    /// Makes the text bold, or takes the bold away.
    pub(crate) bold: Option<bool>,
    /// Makes the text italic, or takes the italic away.
    pub(crate) italic: Option<bool>,
    /// Underlines the text, or takes the underline away.
    pub(crate) underline: Option<bool>,
    /// The font's name, for example `Calibri`.
    pub(crate) font: Option<String>,
    /// The font's size in points, greater than zero.
    pub(crate) size: Option<f64>,
}

impl Format {
    /// Checks that the format says something and every value is usable.
    ///
    /// # Errors
    ///
    /// [`OfficeError::Invalid`] when no field is given, the font is blank or
    /// the size is not a positive finite number.
    pub(crate) fn check(&self) -> Result<(), OfficeError> {
        let empty = self.bold.is_none()
            && self.italic.is_none()
            && self.underline.is_none()
            && self.font.is_none()
            && self.size.is_none();
        if empty {
            return Err(OfficeError::Invalid(
                "give at least one formatting value".to_owned(),
            ));
        }
        if let Some(font) = &self.font
            && font.trim().is_empty()
        {
            return Err(OfficeError::Invalid("the font name is empty".to_owned()));
        }
        if let Some(size) = self.size
            && (!size.is_finite() || size <= 0.0)
        {
            return Err(OfficeError::Invalid(
                "the font size must be greater than zero".to_owned(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::Format;

    #[test]
    fn an_empty_format_is_refused() {
        assert!(Format::default().check().is_err());
    }

    #[test]
    fn a_known_field_is_enough() {
        let bold = Format {
            bold: Some(true),
            ..Format::default()
        };
        assert!(bold.check().is_ok());
    }

    #[test]
    fn a_blank_font_or_a_bad_size_is_refused() {
        let blank = Format {
            font: Some("  ".to_owned()),
            ..Format::default()
        };
        assert!(blank.check().is_err());
        for size in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            let bad = Format {
                size: Some(size),
                ..Format::default()
            };
            assert!(bad.check().is_err(), "{size}");
        }
    }
}
