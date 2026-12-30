//! The numbers of a request that read two ways: 3.500 is 3500 in French and
//! 3.5 in English, 2,500 the other way round (JAR-567).

use std::borrow::Cow;

use jarvis_protocol::Lang;

mod en;
mod fr;

/// `request` with each number that reads two ways written the way that reads
/// one, in `lang`: 2,500 as 2,5 and 3.500 as 3500, the same values. The model
/// takes either reading, and told which one beside the request, or by the
/// tool that counts, it still answers with its own.
pub(super) fn plain(request: &str, lang: Lang) -> Cow<'_, str> {
    if !request.contains(SIGNS) {
        return Cow::Borrowed(request);
    }
    request
        .split_inclusive(char::is_whitespace)
        .map(|word| {
            let start = word.len() - word.trim_start_matches(['(', '«', '"']).len();
            let (before, rest) = word.split_at(start);
            let end = rest
                .find(|c: char| !c.is_ascii_digit() && !SIGNS.contains(&c))
                .unwrap_or(rest.len());
            let number = rest[..end].trim_end_matches(SIGNS);
            let after = &rest[number.len()..];
            // `3.500.pdf` is a name, and `3.500-1` who knows.
            let alone = after
                .trim_start_matches(SIGNS)
                .chars()
                .all(|c| !c.is_ascii_digit() && !['-', '/', '_', '@', ':'].contains(&c))
                && !after.trim_end().trim_end_matches(SIGNS).contains(SIGNS);
            match one_way(number, lang) {
                Some(value) if alone => Cow::Owned(format!("{before}{value}{after}")),
                _ => Cow::Borrowed(word),
            }
        })
        .collect::<String>()
        .into()
}

/// What sets thousands or decimals apart.
const SIGNS: [char; 2] = ['.', ','];

/// `number` without the sign of its thousands, or the zeros that end its
/// decimals, when it reads two ways.
fn one_way(number: &str, lang: Lang) -> Option<String> {
    let (before, after) = number.split_once(SIGNS)?;
    let digits = |part: &str| part.chars().all(|c| c.is_ascii_digit());
    let two_ways = (1..=3).contains(&before.len())
        && !before.starts_with('0')
        && after.len() == 3
        && digits(before)
        && digits(after);
    let thousands = match lang {
        Lang::Fr => fr::THOUSANDS,
        Lang::En => en::THOUSANDS,
    };
    two_ways.then(|| {
        if number.contains(thousands) {
            format!("{before}{after}")
        } else {
            let decimals = number.trim_end_matches('0').trim_end_matches(SIGNS);
            decimals.to_owned()
        }
    })
}

#[cfg(test)]
mod tests {
    use super::{Lang, plain};

    #[test]
    fn a_number_that_reads_two_ways_is_written_one_way() {
        for (lang, request, told) in [
            (Lang::Fr, "2,500 kilos ?", "2,5 kilos ?"),
            (Lang::En, "2,500 kilos?", "2500 kilos?"),
            (Lang::Fr, "10.000 €, moins 3.500.", "10000 €, moins 3500."),
            (Lang::Fr, "(3.500€, 1,200kg)", "(3500€, 1,2kg)"),
            (Lang::En, "3.500 by 8.125", "3.5 by 8.125"),
            (Lang::Fr, "8,125 et 1,000", "8,125 et 1"),
        ] {
            assert_eq!(plain(request, lang), told);
        }
    }

    #[test]
    fn anything_else_is_left_as_it_is() {
        for request in [
            "",
            "Bonjour,  toi.\n",
            "3,5 % de 2349.90",
            "1.250.000 et 1 250",
            "0,125",
            "192.168.100.200",
            "le 25.12.2026",
            "ouvre 3.500.pdf et v3.500",
            "3.500-1 3.500/2 3.500:80 3.500@a.fr",
        ] {
            assert_eq!(plain(request, Lang::Fr), request);
        }
    }
}
