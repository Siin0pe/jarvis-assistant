use proptest::prelude::{Strategy, any, prop, prop_assert, prop_assert_eq, prop_oneof, proptest};
use proptest::sample::select;

use super::SentenceSplitter;

/// All the sentences of `text`, fed at once.
fn split(text: &str) -> Vec<String> {
    let mut splitter = SentenceSplitter::new();
    let mut sentences = splitter.feed(text);
    sentences.extend(splitter.flush());
    sentences
}

/// Same, fed one character at a time, as a slow stream would.
fn split_streamed(text: &str) -> Vec<String> {
    let mut splitter = SentenceSplitter::new();
    let mut sentences = Vec::new();
    for c in text.chars() {
        sentences.extend(splitter.feed(&c.to_string()));
    }
    sentences.extend(splitter.flush());
    sentences
}

#[test]
fn splits_french_with_its_spaces() {
    assert_eq!(
        split("Bonjour ! Comment vas-tu ? Très bien. Et toi"),
        ["Bonjour !", "Comment vas-tu ?", "Très bien.", "Et toi"]
    );
}

#[test]
fn splits_english() {
    assert_eq!(
        split("Hi there. How are you? Great!"),
        ["Hi there.", "How are you?", "Great!"]
    );
}

#[test]
fn keeps_numbers_addresses_and_times_whole() {
    assert_eq!(
        split("Il fait 21.5 degrés. Va sur jarvis.fr. Il est 14 h 30."),
        [
            "Il fait 21.5 degrés.",
            "Va sur jarvis.fr.",
            "Il est 14 h 30."
        ]
    );
}

#[test]
fn keeps_abbreviations_and_initials() {
    assert_eq!(
        split("M. Dupont et Mme Durand arrivent. J. K. Rowling écrit. Par ex. ceci, e.g. that."),
        [
            "M. Dupont et Mme Durand arrivent.",
            "J. K. Rowling écrit.",
            "Par ex. ceci, e.g. that."
        ]
    );
}

#[test]
fn keeps_abbreviations_of_eras_and_pages_in_their_sentence() {
    assert_eq!(
        split("Il est né en 100 av. J.-C. et mort en 44 av. J.-C. selon les textes."),
        ["Il est né en 100 av. J.-C. et mort en 44 av. J.-C. selon les textes."]
    );
    assert_eq!(
        split("Il a vécu apr. J.-C. selon les textes."),
        ["Il a vécu apr. J.-C. selon les textes."]
    );
    assert_eq!(
        split("Voir p. 12 pour le détail. Puis tourner la page."),
        ["Voir p. 12 pour le détail.", "Puis tourner la page."]
    );
}

#[test]
fn keeps_runs_of_marks_together() {
    assert_eq!(
        split("Attends... Bon ! Quoi ?! Oui… Non."),
        ["Attends...", "Bon !", "Quoi ?!", "Oui…", "Non."]
    );
}

#[test]
fn keeps_closing_quotes_with_their_sentence() {
    assert_eq!(
        split("Il a dit : « Bonjour. » Puis il est parti. He said \"Hi.\" Then left."),
        [
            "Il a dit : « Bonjour. »",
            "Puis il est parti.",
            "He said \"Hi.\"",
            "Then left."
        ]
    );
}

#[test]
fn says_list_items_one_by_one() {
    assert_eq!(
        split("Voici :\n- le budget\n- le planning\n1. Ouvrir le fichier\n2. Le relire"),
        [
            "Voici :",
            "- le budget",
            "- le planning",
            "1. Ouvrir le fichier",
            "2. Le relire"
        ]
    );
}

#[test]
fn a_slow_stream_gives_the_same_sentences() {
    for text in [
        "Bonjour ! Il fait 21.5 degrés. M. Dupont arrive…",
        "Il a dit : « Bonjour. » Puis il est parti. Va sur jarvis.fr.",
        "Voici :\n1. Ouvrir\n2. Lire. Fin ?! Oui",
    ] {
        assert_eq!(split_streamed(text), split(text), "{text}");
    }
}

#[test]
fn a_flush_with_nothing_left_keeps_the_line_breaks() {
    let mut splitter = SentenceSplitter::new();
    splitter.feed_lines("Voici.\n");
    assert!(splitter.flush_lines().is_none());
    let next = splitter.feed_lines("La suite.\n");
    assert_eq!(next.first().map(|sentence| sentence.breaks), Some(1));
}

#[test]
fn releases_a_sentence_as_soon_as_the_next_character_arrives() {
    let mut splitter = SentenceSplitter::new();
    assert_eq!(splitter.feed("Bonjour."), Vec::<String>::new());
    assert_eq!(splitter.feed(" "), Vec::<String>::new());
    assert_eq!(splitter.feed("C"), ["Bonjour."]);
}

#[test]
fn waits_when_a_dot_may_be_a_decimal_point() {
    let mut splitter = SentenceSplitter::new();
    assert_eq!(splitter.feed("Il fait 21."), Vec::<String>::new());
    assert_eq!(splitter.feed("5 degrés. "), Vec::<String>::new());
    assert_eq!(splitter.feed("Ok"), ["Il fait 21.5 degrés."]);
}

#[test]
fn tells_which_sentences_start_a_line() {
    let mut splitter = SentenceSplitter::new();
    let mut sentences = Vec::new();
    for delta in ["Un. Deux.", "\n", "Trois.", "\n\nQua", "tre."] {
        sentences.extend(splitter.feed_lines(delta));
    }
    sentences.extend(splitter.flush_lines());
    let breaks: Vec<(&str, usize)> = sentences
        .iter()
        .map(|sentence| (sentence.text.as_str(), sentence.breaks))
        .collect();
    assert_eq!(
        breaks,
        [("Un.", 0), ("Deux.", 0), ("Trois.", 1), ("Quatre.", 2)]
    );
}

#[test]
fn flush_returns_the_rest_once() {
    let mut splitter = SentenceSplitter::new();
    assert_eq!(
        splitter.feed("  une phrase sans point  "),
        Vec::<String>::new()
    );
    assert_eq!(splitter.flush().as_deref(), Some("une phrase sans point"));
    assert_eq!(splitter.flush(), None);
    assert_eq!(splitter.feed("   \n  "), Vec::<String>::new());
    assert_eq!(splitter.flush(), None);
}

/// The sentences of `text` fed in pieces cut at `cuts`, character
/// offsets taken modulo the length, as the model's deltas would.
fn split_in_pieces(text: &str, cuts: &[usize]) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut offsets: Vec<usize> = cuts.iter().map(|cut| cut % (chars.len() + 1)).collect();
    offsets.extend([0, chars.len()]);
    offsets.sort_unstable();
    offsets.dedup();
    let mut splitter = SentenceSplitter::new();
    let mut sentences = Vec::new();
    for range in offsets.windows(2) {
        let piece: String = chars[range[0]..range[1]].iter().collect();
        sentences.extend(splitter.feed(&piece));
    }
    sentences.extend(splitter.flush());
    sentences
}

/// Text made of what the splitter looks at: abbreviations, initials,
/// numbers, addresses, runs of marks, quotes and every kind of space.
fn tricky_text() -> impl Strategy<Value = String> {
    let token = select(vec![
        "Bonjour", "été", "M", "Mme", "e.g", "i.e", "J", "K", "jarvis", "fr", "21", "1", "5", ".",
        ".", ".", "!", "?", "…", "...", "?!", ",", "«", "»", "\"", "“", "”", "’", "'", "(", ")",
        "[", "]", "-", " ", " ", " ", "  ", "\n", "\u{a0}", "\t", "\r\n",
    ]);
    prop::collection::vec(token, 0..40).prop_map(|tokens| tokens.concat())
}

fn any_text() -> impl Strategy<Value = String> {
    prop_oneof![tricky_text(), any::<String>()]
}

fn without_spaces(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

proptest! {
    #[test]
    fn any_cut_gives_the_same_sentences(
        text in any_text(),
        cuts in prop::collection::vec(any::<usize>(), 0..12),
    ) {
        prop_assert_eq!(split_in_pieces(&text, &cuts), split(&text));
    }

    #[test]
    fn a_character_at_a_time_gives_the_same_sentences(text in tricky_text()) {
        prop_assert_eq!(split_streamed(&text), split(&text));
    }

    #[test]
    fn sentences_keep_every_character_and_are_trimmed(text in any_text()) {
        let sentences = split(&text);
        prop_assert_eq!(without_spaces(&sentences.concat()), without_spaces(&text));
        for sentence in &sentences {
            prop_assert!(!sentence.is_empty());
            prop_assert_eq!(sentence.trim(), sentence.as_str());
        }
    }
}
