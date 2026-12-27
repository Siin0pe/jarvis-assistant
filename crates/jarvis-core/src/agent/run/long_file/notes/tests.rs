use super::{CUT, kept};

const PART: &str = "Le trésorier a présenté les comptes : 1 240 euros de cotisations.
Petit point pratique : la réunion de l'équipe, prévue mardi, est déplacée au
jeudi 14 janvier à 15 h 30, en salle B 204.
Les bénévoles ont réparé la serre.";
const MOVED: &str = "La réunion de l'équipe, prévue mardi, est déplacée au jeudi 14 janvier à \
                     15 h 30, en salle B 204.";
const ABOUT: &str = "ABOUT: Le compte rendu d'un club de jardinage.";

fn kept_whole(written: &str) -> Option<String> {
    kept(written, PART, true, 2_000)
}

#[test]
fn a_sentence_the_part_does_not_hold_is_left_out() {
    for invented in [
        // What the 4B model wrote, asked when a meeting takes place.
        "La réunion est de déplacée à aujourd'hui.",
        // Its own instructions, given back.
        "Then copy, word for word, the sentences of this part that help.",
        // The sentence, with another day, another hour.
        "La réunion de l'équipe, prévue mardi, est déplacée au jeudi 21 janvier à 15 h 30.",
        "La réunion de l'équipe, prévue mardi, est déplacée au jeudi 14 janvier à 16 h.",
        "Aucune mention d'un garage.",
        "NOTHING",
        "…",
    ] {
        let written = [ABOUT, "\n\n", invented, "\n", MOVED].concat();
        assert_eq!(
            kept_whole(&written),
            Some([ABOUT, "\n", MOVED].concat()),
            "{invented}"
        );
        let written = [ABOUT, "\n", invented].concat();
        assert_eq!(kept_whole(&written).as_deref(), Some(ABOUT), "{invented}");
    }
}

#[test]
fn a_copied_sentence_stays_however_it_is_laid_out() {
    for copied in [
        MOVED,
        "- « la réunion de l’équipe, prévue mardi, est déplacée au jeudi 14 janvier à 15h30 »",
        "1 240 euros",
        "la serre",
    ] {
        let written = [ABOUT, "\n", copied].concat();
        assert_eq!(kept_whole(&written).as_deref(), Some(&*written), "{copied}");
    }
}

#[test]
fn the_first_line_says_what_the_part_is_about_even_without_its_name() {
    let unnamed = "Le compte rendu d'un club de jardinage.";
    let written = [unnamed, "\n", MOVED].concat();
    assert_eq!(kept_whole(&written), Some([ABOUT, "\n", MOVED].concat()));
    // Unless it is copied from the part.
    assert_eq!(kept_whole(MOVED).as_deref(), Some(MOVED));
    assert_eq!(kept_whole(" \n"), None);
}

#[test]
fn what_does_not_fit_leaves_the_copied_sentences_first() {
    let written = [ABOUT, "\n", MOVED].concat();
    let kept = |written: &str, whole, most| kept(written, PART, whole, most);
    assert_eq!(kept(&written, true, written.len()).as_ref(), Some(&written));
    assert_eq!(
        kept(&written, true, written.len() - 1).as_deref(),
        Some(MOVED)
    );
    // Even with no room left; what a part is about never goes past it.
    assert_eq!(kept(&written, true, 0).as_deref(), Some(MOVED));
    assert_eq!(kept(ABOUT, true, 0), None);
    let about = kept(ABOUT, true, 30).expect("its beginning");
    assert!(about.len() <= 30 && about.ends_with(CUT), "{about}");
    // Stopped while writing: the last line may lack « à 15 h 30 ».
    let stopped = [&written, "\nLes bénévoles ont"].concat();
    assert_eq!(kept(&stopped, false, 2_000), Some([MOVED, CUT].concat()));
}
