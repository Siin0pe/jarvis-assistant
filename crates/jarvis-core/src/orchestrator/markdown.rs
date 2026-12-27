//! What the text of an answer read so far says of the text to come: whether
//! it stands in a fenced code block or in an address. The screen leaves a
//! name as written there, and the voice says nothing of a block. Read one
//! character at a time, so the cuts between deltas change nothing.

/// The fences and addresses of the text read so far.
#[derive(Debug, Default, Clone)]
pub(super) struct Markdown {
    /// The last character read.
    before: Option<char>,
    /// The open code block's fence.
    fence: Option<Fence>,
    /// The quote marks at the start of the line being read.
    quotes: usize,
    line: Line,
    address: Address,
    /// Only the addresses are followed.
    ignores_blocks: bool,
}

/// What opened a code block.
#[derive(Debug, Clone, Copy)]
struct Fence {
    mark: char,
    count: usize,
    /// How many quotes hold the block: it ends with them.
    quotes: usize,
}

impl Fence {
    /// Whether `count` times `mark` closes the block.
    fn closed_by(self, mark: char, count: usize) -> bool {
        mark == self.mark && count >= self.count
    }
}

/// Where the line being read stands, to find a code fence at its start,
/// after the marks of a list or a quote.
#[derive(Debug, Default, Clone, Copy)]
enum Line {
    /// Nothing but spaces and container marks so far.
    #[default]
    Start,
    /// The digits of an ordered list's marker.
    Number,
    /// Past a list's marker, which is one only if a blank follows.
    Marker,
    /// This many of this fence mark.
    Marks(char, usize),
    /// Past an opening fence, on its line.
    Opening(char, usize),
    /// Past a closing fence, with nothing but spaces after it.
    Closing,
    /// Past its start.
    Text,
}

/// How far the word being read is into an address (`scheme://…`).
#[derive(Debug, Default, Clone, Copy)]
enum Address {
    #[default]
    No,
    Colon,
    Slash,
    Inside,
}

impl Markdown {
    /// For a text in which no code block is to be found.
    pub(super) fn ignoring_blocks() -> Self {
        Self {
            ignores_blocks: true,
            ..Self::default()
        }
    }

    /// The last character read.
    pub(super) fn before(&self) -> Option<char> {
        self.before
    }

    /// Whether the word that comes is code or an address, left as written.
    pub(super) fn verbatim(&self) -> bool {
        self.in_code() || matches!(self.address, Address::Inside)
    }

    /// Whether the line being read is in a code block, or is a fence's.
    pub(super) fn in_code(&self) -> bool {
        // A line that starts short of the block's quotes has left the block.
        self.fence
            .is_some_and(|open| !matches!(self.line, Line::Start) || self.quotes >= open.quotes)
            || matches!(self.line, Line::Opening(..) | Line::Marks(_, 3..))
    }

    pub(super) fn pass(&mut self, c: char) {
        self.before = Some(c);
        self.address = match (self.address, c) {
            _ if c.is_whitespace() => Address::No,
            (Address::Inside, _) | (Address::Slash, '/') => Address::Inside,
            (Address::Colon, '/') => Address::Slash,
            (_, ':') => Address::Colon,
            _ => Address::No,
        };
        if self.ignores_blocks {
            return;
        }
        if c == '\n' {
            self.end_line();
            return;
        }
        // The quotes that hold a code block go on in it; any other quote
        // mark, and a list's marker, are code there.
        if matches!(self.line, Line::Start) && !c.is_whitespace() {
            if c == '>' && self.fence.is_none_or(|open| self.quotes < open.quotes) {
                self.quotes += 1;
                return;
            }
            self.leave_quote();
        }
        let in_code = self.fence.is_some();
        self.line = match self.line {
            Line::Start | Line::Marker if c.is_whitespace() => Line::Start,
            Line::Start if !in_code && matches!(c, '-' | '*' | '+') => Line::Marker,
            Line::Start | Line::Number if !in_code && c.is_ascii_digit() => Line::Number,
            Line::Number if matches!(c, '.' | ')') => Line::Marker,
            Line::Start if matches!(c, '`' | '~') => Line::Marks(c, 1),
            Line::Marks(mark, count) if c == mark => Line::Marks(mark, count + 1),
            Line::Marks(mark, count @ 3..) => match self.fence {
                None => Line::Opening(mark, count),
                Some(open) if open.closed_by(mark, count) && c.is_whitespace() => Line::Closing,
                Some(_) => Line::Text,
            },
            // « ```ui.show``` » is code within a line, no fence.
            Line::Opening('`', _) if c == '`' => Line::Text,
            Line::Opening(mark, count) => Line::Opening(mark, count),
            Line::Closing if c.is_whitespace() => Line::Closing,
            Line::Start
            | Line::Number
            | Line::Marker
            | Line::Marks(..)
            | Line::Closing
            | Line::Text => Line::Text,
        };
    }

    /// Ends the line being read, and the word: ahead of a tool call, the text
    /// that follows starts a new one.
    pub(super) fn break_line(&mut self) {
        self.pass('\n');
        self.before = None;
    }

    /// A block ends with the quote that holds it.
    fn leave_quote(&mut self) {
        if self.fence.is_some_and(|open| self.quotes < open.quotes) {
            self.fence = None;
        }
    }

    /// A fence opens or closes its block once its line is over.
    fn end_line(&mut self) {
        if matches!(self.line, Line::Start) {
            self.leave_quote();
        }
        match (self.line, self.fence) {
            (Line::Opening(mark, count) | Line::Marks(mark, count @ 3..), None) => {
                self.fence = Some(Fence {
                    mark,
                    count,
                    quotes: self.quotes,
                });
            }
            (Line::Marks(mark, count), Some(open)) if open.closed_by(mark, count) => {
                self.fence = None;
            }
            (Line::Closing, _) => self.fence = None,
            _ => {}
        }
        self.line = Line::Start;
        self.quotes = 0;
    }
}
