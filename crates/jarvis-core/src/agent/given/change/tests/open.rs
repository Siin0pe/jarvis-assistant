//! What a request for more time or less that gave no length makes of the
//! messages after it.

use jarvis_protocol::ToolCall;
use serde_json::json;

use super::super::{Moved, REMINDER_CREATE, moved};
use super::{dialogue, dictated, update};

/// Jarvis says « C'est fait » and nothing ran, asks again, or does not
/// understand: the request is open until a change ran.
#[test]
fn a_request_for_more_stays_open_until_a_change_ran() {
    for (first, words) in [
        ("prolonge le minuteur", "rajoute 5 minutes"),
        ("raccourcis le minuteur", "enlève 5 minutes"),
    ] {
        for since in [
            &[
                "De combien ?",
                "5 minutes",
                "Je n'ai pas compris. Dis-moi de combien.",
            ][..],
            &[
                "De combien ?",
                "quelques minutes",
                "Dis-moi combien exactement.",
            ],
            &["De combien ?", "5 ou 10 minutes", "Combien ?"],
            &["De combien ?", "je sais pas", "D'accord."],
            &["Tu veux le changer ?", "oui", "Dis-moi de combien."],
            &["C'est fait."],
            &["Lequel ?", "celui de la cuisson du riz", "De combien ?"],
            &["Lequel ?", "celui du riz, merci", "De combien ?"],
            &[
                "Aucun minuteur pâtes, il y a riz. En créer un ?",
                "non, le riz",
                "De combien ?",
            ],
            &[
                "Aucun minuteur ne s'appelle pâtes, il y a riz.",
                "riz",
                "De combien ?",
            ],
            &[
                "Aucun minuteur ne s'appelle pâtes. Lequel ?",
                "celui du riz",
                "De combien ?",
            ],
            &[
                "Celui des pâtes a sonné, il reste le riz. Je le change ?",
                "oui",
                "De combien ?",
            ],
            &["De combien de minutes veux-tu changer la durée totale ?"],
        ] {
            let turns = [&[first], since, &["5 minutes"]].concat();
            assert_eq!(dictated(&turns).as_deref(), Some(words), "{turns:?}");
        }
    }
    for over in [
        "laisse tomber",
        "ajoute du lait et des œufs à la liste",
        "merci",
        "Non merci.",
        "mets un minuteur",
        "rappel lessive",
    ] {
        let turns = [
            "prolonge le minuteur",
            "De combien ?",
            over,
            "D'accord.",
            "5 minutes",
        ];
        assert_eq!(dictated(&turns).as_deref(), Some("5 minutes"), "{turns:?}");
    }
    let named = [
        "repousse-le",
        "Lequel ?",
        "le rappel du dentiste",
        "De combien ?",
        "5 minutes",
    ];
    assert_eq!(dictated(&named).as_deref(), Some("rajoute 5 minutes"));
    for none in [
        "Aucun minuteur en cours. Tu veux en lancer un ?",
        "Il ne reste aucun minuteur. Tu veux que j'en crée un ?",
        "Aucun minuteur en cours. Tu en veux un ?",
    ] {
        let ask = "Pour combien de temps ?";
        let new = ["prolonge le minuteur", none, "oui", ask, "5 minutes"];
        assert_eq!(dictated(&new), None, "{none}");
    }
}

/// An hour of the clock, or another reminder, after a request for more.
#[test]
fn what_follows_a_request_for_more_may_be_no_length() {
    let create = ToolCall {
        tool: REMINDER_CREATE.to_owned(),
        ..update(json!({ "text": "x", "timeSaid": "10 minutes", "at": "2026-12-26T14:30" }))
    };
    let at = update(json!({ "id": "r1", "at": "2026-12-26T14:30" }));
    for (between, text) in [
        ("Jusqu'à quelle heure ?", "14h30"),
        ("Jusqu'à quelle heure ?", "2 heures"),
        ("De combien ?", "18 heures"),
        ("Jusqu'à quand ?", "midi"),
        ("C'est fait.", "dentiste demain 9 heures"),
        ("De combien ?", "rappel dentiste demain 9 heures"),
        ("C'est fait.", "réunion 14h"),
        ("C'est fait.", "préviens-moi vers 18 heures"),
    ] {
        let turns = dialogue(&["prolonge le minuteur", between, text]);
        assert_eq!(moved(&at, &turns), Moved::Untold, "{between} {text}");
        assert_eq!(moved(&create, &turns), Moved::Untold, "{between} {text}");
    }
    for text in ["pâtes 10 minutes", "préviens-moi après 10 minutes"] {
        let turns = ["prolonge le minuteur", "C'est fait.", text];
        assert_eq!(moved(&create, &dialogue(&turns)), Moved::Untold, "{text}");
        assert_eq!(dictated(&turns), None, "{text}");
    }
}

/// « Raccourcis », then a length: what is left, or what is taken off.
#[test]
fn a_timer_taken_down_ends_where_jarvis_asked() {
    for (question, words) in [
        ("À combien veux-tu le raccourcir ?", "5 minutes"),
        ("Quelle est la nouvelle durée ?", "5 minutes"),
        (
            "Combien de temps doit-il durer, pour le raccourcir ?",
            "5 minutes",
        ),
        (
            "Il dure 20 minutes en tout, de combien ?",
            "enlève 5 minutes",
        ),
        (
            "Combien de minutes veux-tu retirer au total ?",
            "enlève 5 minutes",
        ),
        (
            "Il dure 20 minutes en tout, tu veux enlever combien ?",
            "enlève 5 minutes",
        ),
        (
            "De combien de minutes veux-tu réduire la durée totale ?",
            "enlève 5 minutes",
        ),
        (
            "De combien de minutes changer la durée totale ?",
            "enlève 5 minutes",
        ),
        (
            "La durée totale est de 20 minutes. De combien ?",
            "enlève 5 minutes",
        ),
    ] {
        let turns = ["raccourcis le minuteur", question, "5 minutes"];
        assert_eq!(dictated(&turns).as_deref(), Some(words), "{turns:?}");
    }
    let hour = [
        "prolonge le minuteur de 5 minutes",
        "✓C'est fait.",
        "18 heures",
    ];
    let at = update(json!({ "id": "r1", "at": "2026-12-26T18:00" }));
    assert_eq!(moved(&at, &dialogue(&hour)), Moved::Untold);
}

/// A number alone is of the unit Jarvis asked for, and is asked about otherwise.
#[test]
fn a_number_alone_after_a_request_for_more_needs_its_unit() {
    let more = "prolonge le minuteur";
    let unit = "Minutes ou heures ?";
    for (turns, words) in [
        (
            &[more, "De combien de minutes ?", "5"][..],
            Some("rajoute 5 minutes"),
        ),
        (&[more, "De combien ?", "5"], None),
        (&[more, unit, "5"], None),
        (
            &[more, "De combien ?", "5", unit, "minutes"],
            Some("rajoute 5 minutes"),
        ),
        (
            &[more, "De combien ?", "cinq", unit, "en heures"],
            Some("rajoute 300 minutes"),
        ),
        (
            &[more, "De combien ?", "5", unit, "5 minutes"],
            Some("rajoute 5 minutes"),
        ),
    ] {
        assert_eq!(dictated(turns).as_deref(), words, "{turns:?}");
        let call = update(json!({ "id": "r1", "at": "2026-12-26T03:02" }));
        let told = moved(&call, &dialogue(turns));
        assert!(matches!(told, Moved::Wrong(_)), "{turns:?}: {told:?}");
    }
}
