//! The course model: its kind, its pages and the text read from it.

/// The kind of course file this plugin reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A PDF file.
    Pdf,
    /// A Word `.docx` file.
    Word,
    /// A `PowerPoint` `.pptx` file.
    PowerPoint,
}

impl Kind {
    /// The kind's name, as the model reads it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Pdf => "PDF",
            Self::Word => "Word",
            Self::PowerPoint => "PowerPoint",
        }
    }

    /// What one page of this kind is called: a page, or a slide.
    #[must_use]
    pub const fn page_label(self) -> &'static str {
        match self {
            Self::PowerPoint => "Slide",
            Self::Pdf | Self::Word => "Page",
        }
    }

    /// The plural of [`Kind::page_label`].
    #[must_use]
    pub const fn page_noun(self) -> &'static str {
        match self {
            Self::PowerPoint => "slides",
            Self::Pdf | Self::Word => "pages",
        }
    }
}

/// One page of a Word document or a PDF, or one slide of a presentation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// The page's or slide's number, 1-based.
    pub number: u32,
    /// The page's visible text, without trailing whitespace.
    pub text: String,
}

/// The text of a course, page by page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Course {
    /// The file's kind.
    pub kind: Kind,
    /// The pages or slides read, in order.
    pub pages: Vec<Page>,
    /// How many pages or slides the file holds, even when `pages` was cut.
    pub total: usize,
    /// Whether the text was cut at the tool's size limit.
    pub truncated: bool,
}
