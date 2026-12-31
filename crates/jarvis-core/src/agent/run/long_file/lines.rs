//! The lines of a long file a request names by their place: « les 50 premières
//! lignes », « la ligne 120 ». The model says which ones, and the core takes
//! them from the text itself: given notes alone, the model passed them for the
//! lines, whatever the note told it.

/// What the model reads before the request, to say which lines it names. The
/// examples hold neither the figures nor the words of the tests: the 9B model
/// gave back the figure of a rule with no example.
pub(super) const WHICH_LINES: &str = "A user asked something about a long text file. If the \
request names lines of the file by their number or their rank, write which ones, whatever else it \
asks. Else write NONE. Write nothing else.
« les 7 premières lignes » → FIRST 7
« garde que les trente premieres lignes » → FIRST 30
« résume les 40 premières lignes » → FIRST 40
« the last 25 lines » → LAST 25
« la dernière ligne » → LAST 1
« et les 9 dernières ? » → LAST 9
« lignes 200 à 230 » → LINES 200 230
« que dit la ligne 64 » → LINES 64 64
« résume le fichier et donne les 7 premières lignes » → FIRST 7
« qui l'a écrit ? recopie aussi les 11 dernières lignes » → LAST 11
« résume le fichier en 8 lignes » → NONE
« la ligne qui parle du budget » → NONE
« les 4 premières idées » → NONE
« enlève les 6 premières lignes » → NONE";

/// What the model reads before the same request, once it names lines, to say
/// whether they are all it needs. Asked with [`WHICH_LINES`], in one more word
/// of the answer, it lost the lines of « de quoi ça parle, et recopie les 5
/// dernières lignes ».
pub(super) const REST_TOO: &str = "A user asked for lines of a long text file, and maybe for \
something else about the whole file. Write LINES if what they ask needs these lines only. Write \
FILE if it also needs the rest of the file. Write nothing else.
« garde que les 7 premières lignes » → LINES
« résume les 40 premières lignes » → LINES
« mets les 25 dernières lignes dans un fichier » → LINES
« garde la ligne 64 et enlève le reste » → LINES
« résume le fichier et donne les 7 premières lignes » → FILE
« recopie les 11 dernières lignes et dis moi qui l'a écrit » → FILE";

/// The answer to [`REST_TOO`] of a request that needs the lines only. Any other
/// has the file read too: nothing asked for is left out.
pub(super) const LINES_ONLY: &str = "LINES";

/// The most of the model's answer that is read: the longest one is « LINES
/// 10000 20000 ».
pub(super) const ANSWER_MAX_BYTES: usize = 40;

/// Said when not one of the lines fits, after the notes on the whole file.
pub(super) const TOO_LONG: &str = "[The request also names lines of the file by their place: they \
are too long to be given. Say so, and never give anything above as those lines.]\n";

/// Ends the note before the lines when the model has them alone.
const ALONE: &str = "Give or write them word for word, all of them, unless the request asks \
otherwise. There are more lines than these: never say that the file holds only this.";

/// The same, after the notes on the whole file: told only to give the lines,
/// the 9B model forgot the summary asked for with them.
const AFTER_NOTES: &str = "Answer the rest of the request first, then give these word for word.";

/// Whether `request` holds a number that can be read two ways: « 1 200 » is
/// one thousand two hundred or 1, then 200. No line is taken from a guess.
pub(super) fn is_ambiguous(request: &str) -> bool {
    request.char_indices().any(|(at, c)| {
        let after = &request[at + c.len_utf8()..];
        (c.is_whitespace() || matches!(c, '.' | ',' | '\'' | '’'))
            && request[..at]
                .trim_end()
                .ends_with(|before: char| before.is_ascii_digit())
            && after.chars().take_while(char::is_ascii_digit).count() == 3
    })
}

/// The lines a request names by their place, the first one being 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Named {
    /// So many from the start.
    First(usize),
    /// So many, up to the end.
    Last(usize),
    /// From one to another.
    Between(usize, usize),
}

/// What the model reads beside the lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Beside {
    /// They are all the request needs.
    Nothing,
    /// What the parts of the file gave, before them.
    Notes,
}

/// The lines given to the model.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Given {
    /// The lines, after the note that says which ones they are.
    pub(super) told: String,
    /// How many are given and how many the request names, when they do not
    /// all fit.
    pub(super) cut: Option<(usize, usize)>,
}

impl Named {
    /// What the model `answered` to [`WHICH_LINES`]: `None` when the request
    /// names no line, or for anything else than the lines asked for. `FIRST 1
    /// 200` may be a number in two: it is a range only when `request`, with the
    /// earlier ones it comes with, writes both and not « 1200 », or when it is
    /// one line named twice.
    pub(super) fn parse(answered: &str, request: &str) -> Option<Self> {
        let number = |word: &str| word.parse().ok().filter(|number| *number > 0);
        let written = |number: &str| {
            let mut numbers = request.split(|c: char| !c.is_ascii_digit());
            numbers.any(|written| written == number)
        };
        let answered = answered.trim_end().trim_end_matches('.');
        let words: Vec<_> = answered.split_whitespace().collect();
        match words[..] {
            ["FIRST", count] => Some(Self::First(number(count)?)),
            ["LAST", count] => Some(Self::Last(number(count)?)),
            // One line, its number given once.
            ["LINES", line] => {
                let line = number(line)?;
                Some(Self::Between(line, line))
            }
            // « les lignes 80 à 90 » gave « FIRST 80 90 » too.
            ["LINES" | "FIRST", from, to]
                if to.len() != 3
                    || (from == to || written(from) && written(to))
                        && !written(&[from, to].concat()) =>
            {
                let (from, to) = (number(from)?, number(to)?);
                (from <= to).then_some(Self::Between(from, to))
            }
            _ => None,
        }
    }

    /// How many lines the request names, whatever the file holds.
    const fn count(self) -> usize {
        match self {
            Self::First(count) | Self::Last(count) => count,
            Self::Between(from, to) => (to - from).saturating_add(1),
        }
    }

    /// Whether they go to the end of `text`, or past it.
    pub(super) fn reach_the_end(self, text: &str) -> bool {
        match self {
            Self::First(_) => false,
            Self::Last(_) => true,
            Self::Between(_, to) => to >= text.lines().count(),
        }
    }

    /// These lines of `text`, whole and in at most `most` bytes: those nearest
    /// the end it counts from when they do not all fit. `None` when not one
    /// fits. The model reads `total` for how many lines the file has.
    pub(super) fn of(self, text: &str, total: &str, most: usize, beside: Beside) -> Option<Given> {
        let lines: Vec<_> = text.split_inclusive('\n').collect();
        let count = lines.len();
        let (from, to) = match self {
            Self::First(asked) => (1, asked.min(count)),
            Self::Last(asked) => (count - asked.min(count) + 1, count),
            Self::Between(from, to) => (from, to.min(count)),
        };
        let Some(named) = lines.get(from - 1..to).filter(|named| !named.is_empty()) else {
            let told = format!(
                "[Jarvis read this for you: it has {total} lines, and none of those the request \
                 names. Tell the user so.]\n"
            );
            return Some(Given { told, cut: None });
        };
        let mut left = most;
        let fits = |line: &&&str| {
            let fits = line.len() <= left;
            left = left.saturating_sub(line.len());
            fits
        };
        let (from, to) = if matches!(self, Self::Last(_)) {
            (to + 1 - named.iter().rev().take_while(fits).count(), to)
        } else {
            (from, from + named.iter().take_while(fits).count() - 1)
        };
        let given = to + 1 - from;
        if given == 0 {
            return None;
        }
        let cut = (given < named.len()).then_some((given, self.count()));
        let then = match beside {
            Beside::Nothing => ALONE,
            Beside::Notes => AFTER_NOTES,
        };
        let past = if given < self.count() {
            ", up to the end of the file: the request names lines past it, which do not exist. \
             Tell the user so"
        } else {
            ""
        };
        let mut told = if let Some((given, asked)) = cut {
            format!(
                "[This file has {total} lines. The request asks for {asked}, too many at once: \
                 Jarvis took {given}, from line {from} to line {to}, below as they are, and told \
                 the user so. Say that you have {given} lines, never {asked}, nor that the file \
                 holds only these. {then}]\n"
            )
        } else if beside == Beside::Notes {
            format!(
                "[The request also names lines of the file: lines {from} to {to} of {total}, as \
                 they are{past}. {then}]\n"
            )
        } else {
            format!(
                "[Lines {from} to {to} of {total}, as they are{which}. Jarvis read them for you. \
                 {then}]\n",
                which = if past.is_empty() {
                    ": all those the request names"
                } else {
                    past
                },
            )
        };
        told.extend(lines[from - 1..to].iter().copied());
        if !told.ends_with('\n') {
            told.push('\n');
        }
        Some(Given { told, cut })
    }
}

#[cfg(test)]
mod tests {
    use super::{AFTER_NOTES, Beside, Named, is_ambiguous};

    fn given(answered: &str, text: &str, most: usize) -> Option<(String, Option<(usize, usize)>)> {
        let given = Named::parse(answered, answered).expect("lines").of(
            text,
            "N",
            most,
            Beside::Nothing,
        )?;
        let (_, lines) = given.told.split_once("]\n").expect("a note");
        Some((lines.to_owned(), given.cut))
    }

    #[test]
    fn only_lines_named_by_their_place_are_understood() {
        for (answered, expected) in [
            ("FIRST 50", Some(Named::First(50))),
            ("LAST 1\n", Some(Named::Last(1))),
            ("LINES 100 150", Some(Named::Between(100, 150))),
            ("FIRST 80 90", Some(Named::Between(80, 90))),
            ("LINES 120", Some(Named::Between(120, 120))),
            ("FIRST 50.", Some(Named::First(50))),
            ("LINES 0", None),
            ("LINES", None),
            ("NONE", None),
            ("FIRST", None),
            ("FIRST 0", None),
            ("FIRST -3", None),
            ("LINES 9 3", None),
            ("FIRST 50 LAST 10", None),
            ("FIRST 5: the first 5 lines.", None),
            ("", None),
            ("LINES 1 99999999999999999999999", None),
        ] {
            assert_eq!(Named::parse(answered, answered), expected, "{answered}");
        }
    }

    #[test]
    fn a_number_read_two_ways_is_ambiguous() {
        for request in [
            "les 1 200 premières",
            "la ligne 12\u{202f}500 ?",
            "les 1\u{a0}200\u{a0}000 lignes",
            "les 1.200 premières",
            "les 1  200 premières",
            "les 1'200 premières",
            "les 1’200 premières",
            "the first 1,200 lines",
            "donne les lignes 100 150",
            "les lignes 5 100",
        ] {
            assert!(is_ambiguous(request), "{request}");
        }
        for request in [
            "les 1200 premières",
            "lignes 80 à 900",
            "la ligne 120.",
            "le 3 et 12 mars 2027",
            "lignes 5 et 100",
            "les lignes 5 10",
        ] {
            assert!(!is_ambiguous(request), "{request}");
        }
    }

    #[test]
    fn an_answer_read_two_ways_needs_its_numbers_in_the_request() {
        let request = "lignes 1 à 200";
        let asked = Some(Named::Between(1, 200));
        assert_eq!(Named::parse("LINES 1 200", request), asked);
        assert_eq!(Named::parse("FIRST 1 200", request), asked);
        let twice = Named::parse("LINES 200 200", "la ligne deux cents");
        assert_eq!(twice, Some(Named::Between(200, 200)));
        for request in [
            "les mille deux cents premières",
            "les 1200 premières",
            "- garde les lignes 1 à 200\nThe user's request: plutôt les 1200 premières",
            "1 fichier avec les 1200 premières et un résumé de 200 mots",
        ] {
            assert_eq!(Named::parse("FIRST 1 200", request), None);
            assert_eq!(Named::parse("LINES 1 200", request), None);
        }
    }

    #[test]
    fn the_lines_are_those_of_the_text_whatever_its_ends_and_characters() {
        // The first line is blank, as in the file of the failed try.
        let text = "\né\r\n🙂 trois\nquatre\nfin";
        for (answered, lines) in [
            ("FIRST 3", "\né\r\n🙂 trois\n"),
            ("LAST 2", "quatre\nfin\n"),
            ("LINES 2 2", "é\r\n"),
            ("LINES 4 90", "quatre\nfin\n"),
            ("FIRST 90", "\né\r\n🙂 trois\nquatre\nfin\n"),
        ] {
            let expected = Some((lines.to_owned(), None));
            assert_eq!(given(answered, text, 1_000), expected, "{answered}");
        }
    }

    #[test]
    fn a_line_past_the_end_is_told_missing() {
        let told =
            Named::parse("LINES 7 9", "")
                .expect("lines")
                .of("a\nb\n", "2", 100, Beside::Nothing);
        let told = told.expect("a note").told;
        assert!(told.contains("it has 2 lines, and none"), "{told}");
    }

    #[test]
    fn lines_past_the_end_are_told_missing() {
        for beside in [Beside::Nothing, Beside::Notes] {
            let told = |answered: &str| {
                let named = Named::parse(answered, answered).expect("lines");
                named.of("a\nb\nc\n", "3", 100, beside).expect("lines").told
            };
            assert!(told("LINES 2 9").contains("lines past it"));
            assert!(!told("LINES 2 3").contains("lines past it"));
        }
    }

    #[test]
    fn a_cut_note_says_what_was_asked_and_what_is_given() {
        let named = Named::parse("LINES 2 4", "").expect("lines");
        let given = named.of("un\ndeux\ntrois\nquatre\n", "4", 11, Beside::Notes);
        let given = given.expect("lines");
        assert_eq!(given.cut, Some((2, 3)));
        for said in [
            "has 4 lines",
            "asks for 3,",
            "took 2, from line 2 to line 3",
            AFTER_NOTES,
        ] {
            assert!(given.told.contains(said), "{}", given.told);
        }
    }

    #[test]
    fn lines_that_do_not_fit_are_whole_and_counted() {
        let text = "un\ndeux\ntrois\nquatre\n";
        let cut = |lines: &str, given| Some((lines.to_owned(), Some((given, 4))));
        assert_eq!(given("FIRST 4", text, 9), cut("un\ndeux\n", 2));
        assert_eq!(given("LAST 4", text, 14), cut("trois\nquatre\n", 2));
        // The count the user gave, though the text holds four.
        let of_nine = Some(("un\n".to_owned(), Some((1, 9))));
        assert_eq!(given("FIRST 9", text, 4), of_nine);
        assert_eq!(given("LAST 4", text, 5), None);
        assert_eq!(given("FIRST 4", text, 2), None);
    }
}
