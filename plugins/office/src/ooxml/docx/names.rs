//! The `WordprocessingML` element names the closed-document edits compare, and
//! the schema order of a run's properties.
//!
//! The names are the `OOXML` spelling, the same text `Element::name` holds:
//! [`WordElement::as_str`] gives it back unchanged, so a comparison reads the
//! name here instead of writing the literal again and the written document
//! stays byte for byte the same.

/// An element of `WordprocessingML` named by the closed-document path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum WordElement {
    /// A paragraph: `w:p`.
    Paragraph,
    /// A run: `w:r`.
    Run,
    /// A run's properties: `w:rPr`.
    RunProperties,
    /// A run's text: `w:t`.
    Text,
    /// A section's properties: `w:sectPr`.
    SectionProperties,
    /// The previous properties of a tracked format: `w:rPrChange`.
    RunPropertiesChange,
    /// A rendering hint Word writes at a page boundary:
    /// `w:lastRenderedPageBreak`.
    LastRenderedPageBreak,
    /// A run's font: `w:rFonts`.
    RunFonts,
    /// A run's style: `w:rStyle`.
    RunStyle,
    /// Bold: `w:b`.
    Bold,
    /// Complex-script bold: `w:bCs`.
    BoldComplexScript,
    /// Italic: `w:i`.
    Italic,
    /// Complex-script italic: `w:iCs`.
    ItalicComplexScript,
    /// Capitals: `w:caps`.
    Caps,
    /// Small capitals: `w:smallCaps`.
    SmallCaps,
    /// Strikethrough: `w:strike`.
    Strike,
    /// Double strikethrough: `w:dstrike`.
    DoubleStrike,
    /// Outline: `w:outline`.
    Outline,
    /// Shadow: `w:shadow`.
    Shadow,
    /// Emboss: `w:emboss`.
    Emboss,
    /// Imprint: `w:imprint`.
    Imprint,
    /// No proofing: `w:noProof`.
    NoProof,
    /// Snap to the grid: `w:snapToGrid`.
    SnapToGrid,
    /// Hidden text: `w:vanish`.
    Vanish,
    /// Hidden from the web view: `w:webHidden`.
    WebHidden,
    /// The text colour: `w:color`.
    Color,
    /// Character spacing: `w:spacing`.
    Spacing,
    /// Character width: `w:w`.
    Width,
    /// Kerning: `w:kern`.
    Kerning,
    /// Vertical position: `w:position`.
    Position,
    /// Font size in half-points: `w:sz`.
    Size,
    /// Complex-script font size: `w:szCs`.
    SizeComplexScript,
    /// Highlight: `w:highlight`.
    Highlight,
    /// Underline: `w:u`.
    Underline,
    /// Text effect: `w:effect`.
    Effect,
    /// Border: `w:bdr`.
    Border,
    /// Shading: `w:shd`.
    Shading,
    /// Fit the text to the line: `w:fitText`.
    FitText,
    /// Vertical alignment: `w:vertAlign`.
    VerticalAlign,
    /// Right-to-left text: `w:rtl`.
    RightToLeft,
    /// Complex-script formatting: `w:cs`.
    ComplexScript,
    /// Emphasis mark: `w:em`.
    EmphasisMark,
    /// Language: `w:lang`.
    Language,
    /// East Asian layout: `w:eastAsianLayout`.
    EastAsianLayout,
    /// Special hidden text: `w:specVanish`.
    SpecVanish,
    /// An `OMML` math run: `w:oMath`.
    Math,
}

impl WordElement {
    /// The element's name in `OOXML`.
    #[must_use]
    pub(super) const fn as_str(self) -> &'static str {
        match self {
            Self::Paragraph => "w:p",
            Self::Run => "w:r",
            Self::RunProperties => "w:rPr",
            Self::Text => "w:t",
            Self::SectionProperties => "w:sectPr",
            Self::RunPropertiesChange => "w:rPrChange",
            Self::LastRenderedPageBreak => "w:lastRenderedPageBreak",
            Self::RunFonts => "w:rFonts",
            Self::RunStyle => "w:rStyle",
            Self::Bold => "w:b",
            Self::BoldComplexScript => "w:bCs",
            Self::Italic => "w:i",
            Self::ItalicComplexScript => "w:iCs",
            Self::Caps => "w:caps",
            Self::SmallCaps => "w:smallCaps",
            Self::Strike => "w:strike",
            Self::DoubleStrike => "w:dstrike",
            Self::Outline => "w:outline",
            Self::Shadow => "w:shadow",
            Self::Emboss => "w:emboss",
            Self::Imprint => "w:imprint",
            Self::NoProof => "w:noProof",
            Self::SnapToGrid => "w:snapToGrid",
            Self::Vanish => "w:vanish",
            Self::WebHidden => "w:webHidden",
            Self::Color => "w:color",
            Self::Spacing => "w:spacing",
            Self::Width => "w:w",
            Self::Kerning => "w:kern",
            Self::Position => "w:position",
            Self::Size => "w:sz",
            Self::SizeComplexScript => "w:szCs",
            Self::Highlight => "w:highlight",
            Self::Underline => "w:u",
            Self::Effect => "w:effect",
            Self::Border => "w:bdr",
            Self::Shading => "w:shd",
            Self::FitText => "w:fitText",
            Self::VerticalAlign => "w:vertAlign",
            Self::RightToLeft => "w:rtl",
            Self::ComplexScript => "w:cs",
            Self::EmphasisMark => "w:em",
            Self::Language => "w:lang",
            Self::EastAsianLayout => "w:eastAsianLayout",
            Self::SpecVanish => "w:specVanish",
            Self::Math => "w:oMath",
        }
    }

    /// The run properties, in the order the `w:rPr` schema gives them, so a
    /// property the plugin adds sits where Word expects it.
    pub(super) const RPR_ORDER: [Self; 39] = [
        Self::RunStyle,
        Self::RunFonts,
        Self::Bold,
        Self::BoldComplexScript,
        Self::Italic,
        Self::ItalicComplexScript,
        Self::Caps,
        Self::SmallCaps,
        Self::Strike,
        Self::DoubleStrike,
        Self::Outline,
        Self::Shadow,
        Self::Emboss,
        Self::Imprint,
        Self::NoProof,
        Self::SnapToGrid,
        Self::Vanish,
        Self::WebHidden,
        Self::Color,
        Self::Spacing,
        Self::Width,
        Self::Kerning,
        Self::Position,
        Self::Size,
        Self::SizeComplexScript,
        Self::Highlight,
        Self::Underline,
        Self::Effect,
        Self::Border,
        Self::Shading,
        Self::FitText,
        Self::VerticalAlign,
        Self::RightToLeft,
        Self::ComplexScript,
        Self::EmphasisMark,
        Self::Language,
        Self::EastAsianLayout,
        Self::SpecVanish,
        Self::Math,
    ];
}
