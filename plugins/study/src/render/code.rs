//! The colours of a code example: keywords, strings, comments and numbers,
//! found line by line for the language the model named.
//!
//! A small scanner, not a parser: a course's examples are short, and a token
//! it misreads only takes the wrong colour.

/// What a piece of code is, which sets its colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Token {
    /// Anything else.
    Plain,
    /// A keyword of the language.
    Keyword,
    /// A string or character literal.
    Literal,
    /// A comment.
    Comment,
    /// A number.
    Number,
}

/// The family of a language, which sets its comments and keywords.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Family {
    /// C, C++, Java, JavaScript, Rust and their kin: `//` and `/* */`.
    CLike,
    /// Python and the shells: `#`.
    Script,
    /// SQL: `--`, keywords in any case.
    Sql,
    /// Text drawn as is: no colour.
    Plain,
}

const C_KEYWORDS: &[&str] = &[
    "abstract",
    "async",
    "auto",
    "await",
    "bool",
    "boolean",
    "break",
    "case",
    "catch",
    "char",
    "class",
    "const",
    "continue",
    "default",
    "delete",
    "do",
    "double",
    "else",
    "enum",
    "extends",
    "extern",
    "false",
    "final",
    "float",
    "fn",
    "for",
    "function",
    "goto",
    "if",
    "impl",
    "implements",
    "import",
    "inline",
    "int",
    "interface",
    "let",
    "long",
    "loop",
    "match",
    "mut",
    "namespace",
    "new",
    "null",
    "nullptr",
    "NULL",
    "package",
    "private",
    "protected",
    "pub",
    "public",
    "register",
    "return",
    "self",
    "short",
    "signed",
    "sizeof",
    "static",
    "struct",
    "super",
    "switch",
    "template",
    "this",
    "throw",
    "trait",
    "true",
    "try",
    "typedef",
    "typename",
    "union",
    "unsigned",
    "use",
    "using",
    "var",
    "virtual",
    "void",
    "volatile",
    "while",
];

const SCRIPT_KEYWORDS: &[&str] = &[
    "and", "as", "assert", "async", "await", "break", "case", "class", "continue", "def", "del",
    "do", "done", "elif", "else", "esac", "except", "export", "False", "fi", "finally", "for",
    "from", "function", "global", "if", "import", "in", "is", "lambda", "local", "None",
    "nonlocal", "not", "or", "pass", "raise", "return", "then", "True", "try", "while", "with",
    "yield",
];

const SQL_KEYWORDS: &[&str] = &[
    "alter",
    "and",
    "as",
    "asc",
    "by",
    "count",
    "create",
    "delete",
    "desc",
    "distinct",
    "drop",
    "foreign",
    "from",
    "group",
    "having",
    "in",
    "inner",
    "insert",
    "into",
    "is",
    "join",
    "key",
    "left",
    "like",
    "limit",
    "not",
    "null",
    "on",
    "or",
    "order",
    "outer",
    "primary",
    "references",
    "right",
    "select",
    "set",
    "table",
    "union",
    "update",
    "values",
    "where",
];

/// The tokens of each line of `code`, in `language`.
pub(crate) fn highlight(language: Option<&str>, code: &str) -> Vec<Vec<(Token, String)>> {
    let family = family(language);
    let mut in_comment = false;
    code.lines()
        .map(|line| {
            let line = line.trim_end_matches('\r').replace('\t', "    ");
            if family == Family::Plain {
                return vec![(Token::Plain, line)];
            }
            scan_line(family, &line, &mut in_comment)
        })
        .collect()
}

/// The family of the language the model named; C-like when it named none.
fn family(language: Option<&str>) -> Family {
    let Some(language) = language else {
        return Family::CLike;
    };
    match language.trim().to_ascii_lowercase().as_str() {
        "python" | "py" | "bash" | "sh" | "shell" | "zsh" | "ruby" | "rb" | "r" | "perl"
        | "yaml" | "yml" | "makefile" | "make" => Family::Script,
        "sql" | "mysql" | "postgresql" | "sqlite" | "plsql" => Family::Sql,
        "text" | "txt" | "plain" | "ascii" | "diagram" | "schema" | "schéma" | "output"
        | "console" => Family::Plain,
        _ => Family::CLike,
    }
}

/// The tokens of one line; `in_comment` carries a `/* */` comment from one
/// line to the next.
fn scan_line(family: Family, line: &str, in_comment: &mut bool) -> Vec<(Token, String)> {
    let mut tokens: Vec<(Token, String)> = Vec::new();
    let mut rest = line;
    while !rest.is_empty() {
        let (token, length) = next_token(family, rest, in_comment);
        let (piece, after) = rest.split_at(length);
        match tokens.last_mut() {
            Some((last, text)) if *last == token => text.push_str(piece),
            _ => tokens.push((token, piece.to_owned())),
        }
        rest = after;
    }
    tokens
}

/// The next token of `rest` and its length in bytes, never zero.
fn next_token(family: Family, rest: &str, in_comment: &mut bool) -> (Token, usize) {
    if *in_comment {
        return match rest.find("*/") {
            Some(end) => {
                *in_comment = false;
                (Token::Comment, end + 2)
            }
            None => (Token::Comment, rest.len()),
        };
    }
    let line_comment = match family {
        Family::CLike => rest.starts_with("//"),
        Family::Script => rest.starts_with('#'),
        Family::Sql => rest.starts_with("--"),
        Family::Plain => false,
    };
    if line_comment {
        return (Token::Comment, rest.len());
    }
    if family == Family::CLike && rest.starts_with("/*") {
        *in_comment = true;
        return match rest[2..].find("*/") {
            Some(end) => {
                *in_comment = false;
                (Token::Comment, end + 4)
            }
            None => (Token::Comment, rest.len()),
        };
    }
    let Some(first) = rest.chars().next() else {
        return (Token::Plain, rest.len());
    };
    if first == '"' || first == '\'' {
        return (Token::Literal, literal_length(rest, first));
    }
    if first.is_ascii_digit() {
        let length = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '_'))
            .unwrap_or(rest.len());
        return (Token::Number, length);
    }
    let directive = family == Family::CLike && first == '#';
    if first.is_alphabetic() || first == '_' || directive {
        let start = usize::from(directive);
        let length = rest[start..]
            .find(|c: char| !(c.is_alphanumeric() || c == '_'))
            .map_or(rest.len(), |end| end + start);
        let word = &rest[..length];
        let keyword = directive || is_keyword(family, word);
        return (
            if keyword {
                Token::Keyword
            } else {
                Token::Plain
            },
            length,
        );
    }
    (Token::Plain, first.len_utf8())
}

/// The length of the literal that opens `rest` with `quote`, up to its
/// closing quote or the end of the line; a backslash escapes the next
/// character.
fn literal_length(rest: &str, quote: char) -> usize {
    let mut escaped = false;
    for (index, c) in rest.char_indices().skip(1) {
        if escaped {
            escaped = false;
        } else if c == '\\' {
            escaped = true;
        } else if c == quote {
            return index + c.len_utf8();
        }
    }
    rest.len()
}

/// Whether `word` is a keyword of `family`.
fn is_keyword(family: Family, word: &str) -> bool {
    match family {
        Family::CLike => C_KEYWORDS.contains(&word),
        Family::Script => SCRIPT_KEYWORDS.contains(&word),
        Family::Sql => SQL_KEYWORDS.contains(&word.to_ascii_lowercase().as_str()),
        Family::Plain => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{Token, highlight};

    fn line(language: &str, code: &str) -> Vec<(Token, String)> {
        highlight(Some(language), code).remove(0)
    }

    #[test]
    fn a_c_line_takes_its_colours() {
        assert_eq!(
            line("c", "int *p = &x; // 42"),
            [
                (Token::Keyword, "int".to_owned()),
                (Token::Plain, " *p = &x; ".to_owned()),
                (Token::Comment, "// 42".to_owned()),
            ]
        );
        assert_eq!(
            line("c", "printf(\"%d\\n\", 10);"),
            [
                (Token::Plain, "printf(".to_owned()),
                (Token::Literal, "\"%d\\n\"".to_owned()),
                (Token::Plain, ", ".to_owned()),
                (Token::Number, "10".to_owned()),
                (Token::Plain, ");".to_owned()),
            ]
        );
        assert_eq!(
            line("c", "#include <stdio.h>")[0],
            (Token::Keyword, "#include".to_owned())
        );
    }

    #[test]
    fn a_block_comment_runs_over_its_lines() {
        let lines = highlight(Some("c"), "/* un\ndeux */ x");
        assert_eq!(lines[0], [(Token::Comment, "/* un".to_owned())]);
        assert_eq!(
            lines[1],
            [
                (Token::Comment, "deux */".to_owned()),
                (Token::Plain, " x".to_owned()),
            ]
        );
    }

    #[test]
    fn each_family_has_its_comments_and_keywords() {
        assert_eq!(
            line("python", "def f(): # note")[0],
            (Token::Keyword, "def".to_owned())
        );
        assert_eq!(
            line("python", "x = 1 # note").last(),
            Some(&(Token::Comment, "# note".to_owned()))
        );
        assert_eq!(
            line("sql", "SELECT nom -- tous")[0],
            (Token::Keyword, "SELECT".to_owned())
        );
        assert_eq!(
            line("text", "int x; // pas de couleur"),
            [(Token::Plain, "int x; // pas de couleur".to_owned())]
        );
    }

    #[test]
    fn an_unclosed_string_stops_at_the_end_of_the_line() {
        assert_eq!(
            line("c", "s = \"ouvert"),
            [
                (Token::Plain, "s = ".to_owned()),
                (Token::Literal, "\"ouvert".to_owned()),
            ]
        );
    }
}
