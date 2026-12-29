//! Jarvis's words taken out of a transcript of the user's: when the user
//! talks over him, what the echo canceller leaves of his voice comes in the
//! same utterance, between the user's words, until his voice stops and its
//! tail fades. Those words come as runs of his sentence, in its order.

use std::time::Instant;

use jarvis_protocol::Lang;

use super::{EchoFilter, words};

/// Words in a row of Jarvis's sentence, in its order, that make a run of
/// his echo in a transcript of the user's (proposed: two words of his in a
/// row are common words a request shares with an answer, « il fera », « à
/// Lyon »; three, a piece of his sentence).
pub const ECHO_RUN_WORDS: usize = 3;

impl EchoFilter {
    /// `text`, heard in `lang` at `now` and judged the user's, without the
    /// runs of [`ECHO_RUN_WORDS`] words or more that repeat what Jarvis
    /// says or has just said, in its order: his echo between the user's
    /// words. `text` whole when his echo cannot arrive; the pieces of
    /// `text` kept as they are written, one space between them.
    #[must_use]
    pub fn without_echo(&self, text: &str, lang: Lang, now: Instant) -> String {
        if !self.echo_possible(now) {
            return text.to_owned();
        }
        let pieces: Vec<(&str, Vec<String>)> = text
            .split_whitespace()
            .map(|piece| (piece, words::words(piece, lang)))
            .collect();
        let heard: Vec<&str> = pieces
            .iter()
            .flat_map(|(_, words)| words.iter().map(String::as_str))
            .collect();
        let echo = self.echo_runs(&heard);
        let mut index = 0;
        let mut kept = Vec::new();
        for (piece, words) in &pieces {
            let in_piece = index..index + words.len();
            index = in_piece.end;
            let his = in_piece
                .into_iter()
                .all(|word| echo.get(word).copied().unwrap_or(false));
            if words.is_empty() || !his {
                kept.push(*piece);
            }
        }
        kept.join(" ")
    }

    /// For each word of `heard`, whether it is in a run of his echo.
    fn echo_runs(&self, heard: &[&str]) -> Vec<bool> {
        let sentences: [Vec<&str>; 2] = [
            self.current.iter().map(String::as_str).collect(),
            self.earlier.iter().map(String::as_str).collect(),
        ];
        let mut echo = vec![false; heard.len()];
        let mut start = 0;
        while start < heard.len() {
            let rest = heard.get(start..).unwrap_or_default();
            let run = sentences
                .iter()
                .map(|said| longest_shared(rest, said))
                .max()
                .unwrap_or(0);
            if run >= ECHO_RUN_WORDS {
                for word in echo.iter_mut().skip(start).take(run) {
                    *word = true;
                }
                start += run;
            } else {
                start += 1;
            }
        }
        echo
    }
}

/// How many words at the head of `heard` follow each other somewhere in
/// `said`.
fn longest_shared(heard: &[&str], said: &[&str]) -> usize {
    (0..said.len())
        .map(|from| {
            heard
                .iter()
                .zip(said.get(from..).unwrap_or_default())
                .take_while(|(heard, said)| heard == said)
                .count()
        })
        .max()
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use jarvis_protocol::TurnId;

    use super::{EchoFilter, Instant, Lang};
    use crate::echo::EchoSettings;

    fn speaking(sentence: &str) -> (EchoFilter, Instant) {
        let mut filter = EchoFilter::new(EchoSettings::default());
        let now = Instant::now();
        filter.said(&TurnId::new("t1"), sentence, Lang::Fr, now);
        (filter, now)
    }

    #[test]
    fn his_words_between_the_users_are_taken_out() {
        let (filter, now) =
            speaking("Demain à Lyon, il fera douze degrés avec de la pluie toute la journée.");
        assert_eq!(
            filter.without_echo(
                "Attends, il fera douze degrés avec non, je voulais dire à Paris",
                Lang::Fr,
                now
            ),
            "Attends, non, je voulais dire à Paris"
        );
    }

    #[test]
    fn two_of_his_words_in_a_row_stay_the_users() {
        let (filter, now) = speaking("Demain à Lyon, il fera douze degrés.");
        assert_eq!(
            filter.without_echo("Et à Paris, il fera combien ?", Lang::Fr, now),
            "Et à Paris, il fera combien ?"
        );
    }

    #[test]
    fn once_his_echo_cannot_arrive_the_text_is_whole() {
        let (mut filter, now) = speaking("Il fera douze degrés à Lyon.");
        filter.stopped(&TurnId::new("t1"), now);
        let later = now + EchoSettings::default().tail + Duration::from_millis(1);
        assert_eq!(
            filter.without_echo("Il fera douze degrés à Lyon ?", Lang::Fr, later),
            "Il fera douze degrés à Lyon ?"
        );
    }
}
