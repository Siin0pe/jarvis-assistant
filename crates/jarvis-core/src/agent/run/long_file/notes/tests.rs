use super::{CUT, kept};

const MOVED: &str = "La réunion de l'équipe, prévue mardi, est déplacée au jeudi 14 janvier à \
                     15 h 30, en salle B 204.";
const ABOUT: &str = "ABOUT: Le compte rendu d'un club de jardinage.";

fn kept_whole(written: &str) -> Option<String> {
    kept(written, true, 2_000)
}

#[test]
fn the_first_line_says_what_the_part_is_about_under_its_name() {
    let about = "Le compte rendu d'un club de jardinage.";
    for label in ["**ABOUT:** ", "**ABOUT** : ", "About:\n"] {
        let written = [label, about].concat();
        assert_eq!(kept_whole(&written).as_deref(), Some(ABOUT), "{label}");
    }
    // Without its name, it is a line like the others.
    let written = [about, "\n", MOVED].concat();
    assert_eq!(kept_whole(&written).as_deref(), Some(&*written));
    assert_eq!(kept_whole(" \n"), None);
}

#[test]
fn what_the_model_writes_stays_within_the_room_of_its_part() {
    let written = [ABOUT, "\n", &[MOVED, "\n"].concat().repeat(1_000)].concat();
    for most in [500, 2_000, 20_000] {
        let notes = kept(&written, true, most).expect("some of it");
        assert!(notes.len() <= most && notes.ends_with(CUT), "{notes}");
    }
    // With no room, the copied sentences keep their least.
    let least = kept(&written, true, 0).expect("some of it");
    assert!(least.len() <= 200, "{least}");
}

#[test]
fn what_does_not_fit_leaves_the_copied_sentences_first() {
    let written = [ABOUT, "\n", MOVED].concat();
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
    assert_eq!(kept(&stopped, false, 2_000), Some([&written, CUT].concat()));
    assert_eq!(
        kept(&stopped, false, written.len()),
        Some([MOVED, CUT].concat())
    );
}

#[test]
fn a_line_the_model_did_not_finish_is_left_out_even_alone() {
    let cut = MOVED.split_once(" janvier").expect("a date").0;
    assert_eq!(kept(cut, false, 2_000), None);
    // One that it finished stays, and so does what the part is about.
    let finished = [ABOUT, "\n", MOVED, "\n"].concat();
    let expected = [ABOUT, "\n", MOVED, CUT].concat();
    assert_eq!(kept(&finished, false, 2_000), Some(expected));
    let about = kept(ABOUT, false, 2_000);
    assert_eq!(about, Some([ABOUT, CUT].concat()));
}
