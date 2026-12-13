use super::StepText;

/// Feeds `deltas` and returns what went out, then what the finish sends.
fn play(mut step: StepText, deltas: &[&str], calls: bool) -> (String, String) {
    let mut out = String::new();
    for delta in deltas {
        if let Some(sent) = step.feed(delta) {
            out.push_str(&sent);
        }
    }
    let (text, rest) = step.finish(calls);
    out.extend(rest);
    assert_eq!(text, deltas.concat(), "the model keeps its whole text");
    (out, text)
}

#[test]
fn the_first_step_says_one_sentence_before_its_tools() {
    let (out, _) = play(
        StepText::new(false),
        &[
            "Je cherche",
            " sur le web. Je ",
            "regarde aussi tes fichiers.",
        ],
        true,
    );
    assert_eq!(out, "Je cherche sur le web.");
}

#[test]
fn the_first_sentence_streams_as_it_comes() {
    let mut step = StepText::new(false);
    assert_eq!(step.feed("Je cherche").as_deref(), Some("Je cherche"));
    assert_eq!(step.feed(" sur le web.").as_deref(), Some(" sur le web."));
}

#[test]
fn a_step_after_a_tool_says_nothing_before_its_calls() {
    let (out, _) = play(
        StepText::new(true),
        &["Je n'ai rien trouvé, ", "je cherche encore."],
        true,
    );
    assert_eq!(out, "");
}

#[test]
fn a_step_after_a_tool_that_answers_says_it_whole() {
    let (out, text) = play(
        StepText::new(true),
        &["Il fait 12 degrés", " à Paris. Prends ", "une veste."],
        false,
    );
    assert_eq!(out, text);
}

#[test]
fn an_answer_streams_once_a_further_sentence_starts() {
    let mut step = StepText::new(true);
    assert_eq!(step.feed("Il fait 12 degrés."), None);
    assert_eq!(
        step.feed(" Prends").as_deref(),
        Some("Il fait 12 degrés. Prends")
    );
    assert_eq!(step.feed(" une veste.").as_deref(), Some(" une veste."));
}

#[test]
fn a_first_step_without_tools_says_its_whole_answer() {
    let (out, text) = play(
        StepText::new(false),
        &["Bonjour.", " Il est ", "neuf heures."],
        false,
    );
    assert_eq!(out, text);
}

#[test]
fn an_open_step_streams_everything() {
    let mut step = StepText::open();
    assert_eq!(step.feed("J'ai cherché.").as_deref(), Some("J'ai cherché."));
}
