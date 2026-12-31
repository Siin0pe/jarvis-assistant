use proptest::prelude::{Strategy, any, prop, prop_assert, prop_assert_eq, proptest};
use proptest::sample::select;

use super::SpeechFilter;
use crate::sentence::SentenceSplitter;

fn spoken(sentences: &[&str]) -> Vec<String> {
    let mut filter = SpeechFilter::default();
    sentences
        .iter()
        .filter_map(|sentence| filter.speakable(sentence))
        .collect()
}

#[test]
fn removes_markdown_marks() {
    assert_eq!(
        spoken(&[
            "## Résumé",
            "Le fichier **rapport.docx** est *prêt*.",
            "- le `budget`",
            "Voir [la doc](https://jarvis.fr/doc).",
            "> C'est _urgent_ et ~~faux~~ vrai.",
        ]),
        [
            "Résumé",
            "Le fichier rapport.docx est prêt.",
            "le budget",
            "Voir la doc.",
            "C'est urgent et faux vrai.",
        ]
    );
}

#[test]
fn says_nothing_of_images_and_html() {
    assert_eq!(
        spoken(&["![logo](logo.png) Le logo.", "Une <b>vraie</b> phrase."]),
        ["Le logo.", "Une vraie phrase."]
    );
}

#[test]
fn says_every_sentence_of_the_answer_as_written() {
    let sentences = [
        "Je lance mail.sort sur ta boîte.",
        "L'identifiant du brouillon est r382028250040053540.",
        "Le rappel (0190a5d2-ac96-774b-bcce-b302099a8057) est posé.",
        "Voir https://mail.google.com/mail/?authuser=me@example.com#drafts/19b4 et l'envoyer.",
        "{\"name\": \"weather\", \"arguments\": {\"city\": \"Lyon\"}}",
        "Appelle le 0612345678 ou le +33612345678.",
        "Le 22/12/2026 à 14:00, 1 250,50 € et 20 °C.",
    ];
    assert_eq!(spoken(&sentences), sentences);
}

#[test]
fn says_an_address_written_between_angle_brackets() {
    assert_eq!(
        spoken(&["Écris à <support@jarvis.fr> ou va sur <https://jarvis.fr>."]),
        ["Écris à support@jarvis.fr ou va sur https://jarvis.fr."]
    );
}

#[test]
fn pictograms_are_not_read() {
    assert_eq!(
        spoken(&["✅ C'est fait → regarde • l'écran 🎉"]),
        ["C'est fait regarde l'écran"]
    );
}

#[test]
fn a_sign_that_changes_the_meaning_is_said() {
    let sentence = "Il fait −5 °C, soit ≤ 0 et ≠ 5.";
    assert_eq!(spoken(&[sentence]), [sentence]);
}

#[test]
fn an_accent_after_its_letter_stays() {
    assert_eq!(spoken(&["pre\u{302}t"]), ["pre\u{302}t"]);
}

#[test]
fn skips_code_blocks_rules_and_empty_lines() {
    assert_eq!(
        spoken(&[
            "Voici le code :",
            "```rust",
            "let x = 1;",
            "```",
            "Fin.",
            "---"
        ]),
        ["Voici le code :", "Fin."]
    );
    assert_eq!(spoken(&["**", "  ", "| --- |"]), Vec::<String>::new());
}

/// What is said of `answer`, cut into sentences as a turn cuts it.
fn spoken_answer(answer: &str) -> Vec<String> {
    let mut splitter = SentenceSplitter::new();
    let mut sentences = splitter.feed_lines(answer);
    sentences.extend(splitter.flush_lines());
    let mut filter = SpeechFilter::default();
    sentences
        .iter()
        .filter_map(|sentence| filter.speakable_next(sentence))
        .collect()
}

#[test]
fn a_block_opened_on_a_list_or_quote_line_is_not_read() {
    for block in [
        ["- ```sh", "  ls -la", "  ```"],
        ["1. ```python", "   x = 1", "   ```"],
        ["> ```", "> rm -r build", "> ```"],
    ] {
        let mut lines = block.to_vec();
        lines.push("Suite.");
        assert_eq!(spoken(&lines), ["Suite."], "{block:?}");
    }
}

#[test]
fn inline_code_in_three_backticks_mutes_nothing() {
    assert_eq!(
        spoken(&["```ls``` liste les fichiers.", "Suite."]),
        ["ls liste les fichiers.", "Suite."]
    );
}

#[test]
fn a_quoted_list_number_cut_from_its_fence_still_opens_the_block() {
    assert_eq!(spoken_answer("> 1. ```\n> ls\n> ```\nSuite."), ["Suite."]);
}

#[test]
fn code_cut_by_the_splitter_opens_and_closes_no_block() {
    assert_eq!(
        spoken_answer("Tape ```cd a. ``` puis valide.\nSuite."),
        ["Tape cd a.", "Suite."]
    );
    assert_eq!(
        spoken_answer("> ```\n> echo a. ```\n> ```\nSuite."),
        ["Suite."]
    );
}

#[test]
fn a_blank_line_ends_a_quoted_block_left_open() {
    assert_eq!(spoken_answer("> ```\n> ls\n\n> Suite."), ["Suite."]);
}

#[test]
fn a_line_break_in_a_whole_line_opens_no_block() {
    let announcement = "Je vais écrire « Voici :\n```\nls », je le fais ?";
    let said = SpeechFilter::default().speakable(announcement);
    assert!(
        said.as_ref()
            .is_some_and(|said| said.contains("je le fais")),
        "{said:?}"
    );
}

#[test]
fn non_call_model_markup_cited_in_a_sentence_is_still_spoken() {
    assert_eq!(
        spoken(&[
            "La balise `</think>` ferme la réflexion.",
            "Le marqueur <|eot|> termine le tour.",
        ]),
        [
            "La balise </think> ferme la réflexion.",
            "Le marqueur <|eot|> termine le tour.",
        ]
    );
}

#[test]
fn emphasis_across_sentences_is_not_read() {
    assert_eq!(
        spoken(&["**Attention.", "Ne supprime rien.**"]),
        ["Attention.", "Ne supprime rien."]
    );
}

#[test]
fn underscores_inside_a_word_are_kept() {
    // The last one writes its accent after its letter.
    let sentence = "Ouvre mon_fichier.txt, a__b, load_skillet et cafe\u{301}_menu.pdf.";
    assert_eq!(spoken(&[sentence]), [sentence]);
}

#[test]
fn keeps_plain_text_escapes_and_underscores_in_names() {
    assert_eq!(
        spoken(&["Ouvre mon_fichier.txt, c'est tout.", r"Le prix est 3 \* 2."]),
        ["Ouvre mon_fichier.txt, c'est tout.", "Le prix est 3 2."]
    );
}

/// A word, with letters a voice reads.
fn word() -> impl Strategy<Value = String> {
    "[a-zA-Zéèàç0-9]{1,8}"
}

/// One part of a line: its Markdown, and what the voice says of it, if
/// anything.
fn part() -> impl Strategy<Value = (String, Option<String>)> {
    let kind = select(vec![
        "plain",
        "strong",
        "em",
        "underscore",
        "both",
        "nested",
        "code",
        "strike",
        "tilde",
        "escaped",
        "link",
        "titled",
        "html",
        "image",
        "autolink",
        "email",
    ]);
    (kind, word(), "[a-z0-9]{1,8}").prop_map(|(kind, word, ascii)| {
        let same = |markdown: String| (markdown, Some(word.clone()));
        match kind {
            "plain" => same(word.clone()),
            "strong" => same(format!("**{word}**")),
            "em" => same(format!("*{word}*")),
            "underscore" => same(format!("_{word}_")),
            "both" => same(format!("***{word}***")),
            "nested" => same(format!("**_{word}_**")),
            "tilde" => same(format!("~{word}~")),
            "escaped" => same(format!(r"\*{word}\*")),
            "titled" => same(format!("[{word}](https://jarvis.fr \"{word}\")")),
            "code" => same(format!("`{word}`")),
            "strike" => same(format!("~~{word}~~")),
            "link" => same(format!("[{word}](https://jarvis.fr/{word})")),
            "html" => same(format!("<b>{word}</b>")),
            "image" => (format!("![{word}](https://jarvis.fr/{word}.png)"), None),
            "autolink" => {
                let address = format!("https://jarvis.fr/{word}");
                (format!("<{address}>"), Some(address))
            }
            // CommonMark sees an address only in ASCII.
            _ => {
                let address = format!("{ascii}@jarvis.fr");
                (format!("<{address}>"), Some(address))
            }
        }
    })
}

/// A line of Markdown, and what the voice must say of it.
fn markdown_line() -> impl Strategy<Value = (String, Option<String>)> {
    let prefix = select(vec![
        "", "# ", "### ", "- ", "* ", "+ ", "> ", "1. ", "> - ",
    ]);
    (prefix, prop::collection::vec(part(), 0..6)).prop_map(|(prefix, parts)| {
        let markdown: Vec<String> = parts.iter().map(|(markdown, _)| markdown.clone()).collect();
        let spoken: Vec<String> = parts.into_iter().filter_map(|(_, spoken)| spoken).collect();
        let line = format!("{prefix}{}", markdown.join(" "));
        (line, (!spoken.is_empty()).then(|| spoken.join(" ")))
    })
}

/// A line that does not open or close a code fence.
fn code_line() -> impl Strategy<Value = String> {
    any::<String>().prop_filter("not a fence", |line| {
        let line = line.trim();
        !line.starts_with("```") && !line.starts_with("~~~")
    })
}

proptest! {
    #[test]
    fn says_the_words_of_any_markdown_and_nothing_else(
        (line, expected) in markdown_line(),
    ) {
        prop_assert_eq!(SpeechFilter::default().speakable(&line), expected, "{}", line);
    }

    #[test]
    fn says_nothing_inside_a_code_block(
        before in prop::collection::vec(markdown_line(), 0..3),
        code in prop::collection::vec(code_line(), 0..4),
        after in prop::collection::vec(markdown_line(), 0..3),
    ) {
        let mut lines: Vec<String> = before.iter().map(|(line, _)| line.clone()).collect();
        lines.push("```text".to_owned());
        lines.extend(code);
        lines.push("```".to_owned());
        lines.extend(after.iter().map(|(line, _)| line.clone()));
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        let expected: Vec<String> =
            before.into_iter().chain(after).filter_map(|(_, spoken)| spoken).collect();
        prop_assert_eq!(spoken(&lines), expected);
    }

    #[test]
    fn any_text_gives_clean_words_or_nothing(
        sentences in prop::collection::vec(any::<String>(), 0..6),
    ) {
        let sentences: Vec<&str> = sentences.iter().map(String::as_str).collect();
        for text in spoken(&sentences) {
            prop_assert!(text.chars().any(char::is_alphanumeric), "{:?}", text);
            prop_assert!(!text.contains(['*', '`']), "{:?}", text);
            prop_assert_eq!(text.split_whitespace().collect::<Vec<_>>().join(" "), text.as_str());
        }
    }
}
