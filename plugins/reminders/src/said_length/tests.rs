//! The lengths read, the ones only seen, and what is none.

use std::time::Duration;

use super::scan::lengths;
use super::{SaidLength, gives, is_bare_number, is_unread, names_a_timer, read, says_from_now};

fn of(seconds: u64) -> SaidLength {
    SaidLength::Of(Duration::from_secs(seconds))
}

#[test]
fn a_length_is_read_in_french_and_in_english() {
    for (said, expected) in [
        ("dans dix minutes", 600),
        ("dix minutes", 600),
        ("10 minutes à partir de maintenant", 600),
        ("de 10min", 600),
        ("un minuteur de dix minutes", 600),
        ("d'ici vingt et une minutes", 21 * 60),
        ("90 secondes", 90),
        ("quatre-vingt-dix secondes", 90),
        ("deux minutes trente", 150),
        ("une minute et demie", 90),
        ("une seconde", 1),
        ("one second", 1),
        ("a ninety second timer", 90),
        ("dans une heure", 3_600),
        ("dans une heure et demie", 5_400),
        ("dans une heure et quart", 4_500),
        ("dans 1h30", 5_400),
        ("dans une heure cinq", 3_900),
        ("dans deux heures et dix minutes", 7_800),
        ("dans 30 heures", 108_000),
        ("une demi-heure", 1_800),
        ("1/2 heure", 1_800),
        ("dans un quart d'heure", 900),
        ("trois quarts d'heure", 2_700),
        ("3/4 d'heure", 2_700),
        ("in ten minutes", 600),
        ("ten minutes from now", 600),
        ("in an hour and a half", 5_400),
        ("in one and a half hours", 5_400),
        ("half an hour", 1_800),
        ("in a quarter of an hour", 900),
        ("a 5-minute timer", 300),
        ("a timer for ten minutes", 600),
        ("compte à rebours de dix minutes", 600),
        ("un minuteur d'une heure", 3_600),
        ("sur dix minutes", 600),
        ("encore dix minutes", 600),
        ("à dix minutes", 600),
        ("5 m", 300),
        ("un minuteur de neuf minutes", 540),
        ("vingt-neuf minutes", 1_740),
        ("dix minutes tout de suite", 600),
        ("dix minutes pour les pâtes", 600),
        ("de deux heures", 7_200),
    ] {
        assert_eq!(read(said, true), Some(of(expected)), "{said}");
    }
}

#[test]
fn a_length_is_read_in_everyday_words() {
    for (said, expected) in [
        ("dans 1,5 heure", 5_400),
        ("1,5 heure", 5_400),
        ("une virgule cinq heure", 5_400),
        ("one point five hours", 5_400),
        ("une quinzaine de minutes", 900),
        ("une dixaine de minutes", 600),
        ("deux dizaines de minutes", 1_200),
        ("dizaine de minutes", 600),
        ("une dizaine de secondes", 10),
        ("dans une dizaine de minutes avant que ça brûle", 600),
        ("deux petites minutes et trente secondes", 150),
        ("2 toutes petites minutes", 120),
        ("une petite heure", 3_600),
        ("a couple of minutes", 120),
        ("a dozen minutes", 720),
        ("a good ten minutes", 600),
        ("ten little minutes please", 600),
        ("10 minuttes", 600),
        ("10 mns", 600),
        ("10 mints", 600),
        ("dans 2 eures", 7_200),
        ("a peu pres 10 minutes", 600),
        ("au bout de 10 minutes", 600),
        ("dix minutes plus tard", 600),
        ("mets un minuteur de dix minutes s'il te plaît", 600),
        ("dix minutes environ, stp", 600),
        ("10 minutes jarvis", 600),
        ("10 minutes jarvisse", 600),
        ("10 minutes j'arvis", 600),
        ("10 minutes merci beaucoup", 600),
        ("10 minutes grand max", 600),
        ("euh disons 10 minutes", 600),
        ("juste 10 minutes exactement", 600),
        ("quarente cinq minutes", 2_700),
        ("vint cinq minutes", 1_500),
        ("dis sept minutes", 1_020),
        ("septante cinq minutes", 4_500),
        ("nonante cinq minutes", 5_700),
        ("quatrevingt dix minutes", 5_400),
        ("twenti five minutes", 1_500),
        ("1½ heure", 5_400),
        ("2 1/2 heures", 9_000),
        ("1/2h", 1_800),
        ("cinq ptites minutes", 300),
        ("une 20aine de minutes", 1_200),
        ("un quart dheure", 900),
        ("trois-quarts d'heure", 2_700),
        ("le quart d'une heure", 900),
        ("dixhuit minutes", 1_080),
        ("2'30", 150),
        ("3 longues minutes", 180),
        ("un deuxième minuteur de 5 minutes", 300),
        ("10 minutes à 200°", 600),
        ("dan une heure", 3_600),
        ("deux demi-heures", 3_600),
    ] {
        assert_eq!(read(said, true), Some(of(expected)), "{said}");
    }
}

#[test]
fn a_length_is_read_among_the_words_of_a_request() {
    for (said, expected) in [
        ("mais un minuteur de une dizaine de minutes stp", 600),
        ("tu peux me mettre un minuteur de 5 minutes", 300),
        ("rappelle-moi dans 5 minutes", 300),
        ("genre 5 minutes", 300),
        ("met plutot 5 minutes", 300),
        ("passe-le à 15 minutes", 900),
        ("non, 15 minutes", 900),
        ("make it 15 minutes", 900),
        ("ouais 10 minutes ça ira", 600),
        ("j'aimerais bien 10 minutes", 600),
        ("pour les endives dix minutes", 600),
        ("10 minutes pour un épisode de 40 minutes", 600),
        ("pour deux œufs dix minutes", 600),
        ("je veux 10 minutes merci d'avance", 600),
        ("un quar d'heure", 900),
        ("cinque minutes", 300),
        ("2 minutes, 30 secondes", 150),
        ("d'ici environ une heure", 3_600),
        ("d'ici genre 2h", 7_200),
        ("du coup 10 minutes sil te plait", 600),
        ("il me faut 10 minutes là", 600),
        ("pâtes 11 minutes", 660),
        ("œufs 3 minutes", 180),
        ("pour les pâtes dix minutes", 600),
        ("dix minutes les pâtes", 600),
        ("vint et une minutes", 1_260),
        ("carante cinq minutes", 2_700),
        ("d'ici 24 heures", 86_400),
        ("d'ici 48h", 172_800),
        ("a second 10 minute timer", 600),
        ("30''", 30),
        ("35 minutes à 180°C", 2_100),
        ("dans 10 minutes pour le quart d'heure de lecture", 600),
        ("10 minutes dans le four", 600),
        ("10 minutes au four", 600),
        ("10 minutes à feu doux", 600),
        ("dans les 10 prochaines minutes", 600),
        ("un second minuteur de 5 minutes", 300),
        ("a second timer for 5 minutes", 300),
        ("une demi-heure et 5 minutes", 2_100),
        ("encore une fois dans 10 minutes", 600),
        ("10 minutes pour le train de 18h", 600),
        ("dans 1h30 sous la pluie", 5_400),
        ("ds une heure", 3_600),
        ("3 minutes 00", 180),
        ("pour 4 personnes, 10 minutes", 600),
        ("à 180 degrés pendant 10 minutes", 600),
        ("10 minutes à 180 degrés", 600),
        ("10 minutes avant de partir", 600),
        ("un autre minuteur de 5 minutes", 300),
        ("une alarme dans 5 minutes", 300),
    ] {
        assert_eq!(read(said, true), Some(of(expected)), "{said}");
    }
}

#[test]
fn an_hour_alone_may_be_one_of_the_clock() {
    for (said, seconds) in [
        ("une heure", 3_600),
        ("pour deux heures", 7_200),
        ("1h30", 5_400),
        ("18 h 30", 66_600),
        ("9 heures 30 minutes", 34_200),
        ("bon, 18h", 64_800),
        ("8h petit déjeuner", 28_800),
        ("dans mon bureau 18h", 64_800),
        ("dans deux jours, 14h", 50_400),
    ] {
        let or_clock = Some(SaidLength::OrClock {
            length: Duration::from_secs(seconds),
            purpose: said.starts_with("pour"),
        });
        assert_eq!(read(said, true), or_clock, "{said}");
        assert_eq!(read(said, false), or_clock, "{said}");
    }
}

#[test]
fn a_number_alone_has_no_unit() {
    for said in [
        "dans dix",
        "in 10",
        "un minuteur de dix",
        "pendant dix",
        "dix",
        "dix stp",
        "dix s'il te plaît",
        "dans 1,5",
    ] {
        assert_eq!(read(said, false), Some(SaidLength::NoUnit), "{said}");
    }
    // « Rappelle-moi pour dix » may be ten o'clock.
    for said in ["pour dix", "à dix"] {
        assert_eq!(read(said, false), None, "{said}");
        assert_eq!(read(said, true), Some(SaidLength::NoUnit), "{said}");
    }
    // Hours too, once « au bout de » is « dans ».
    assert_eq!(read("au bout de 2 heures", false), Some(of(7_200)));
    assert_ne!(read("pendant le match de 21h", false), Some(of(75_600)));
    assert!(is_bare_number("dix-huit"));
    assert!(!is_bare_number("dans dix"));
    assert!(!is_bare_number("dix minutes"));
}

#[test]
fn a_length_beside_what_may_change_it_is_none() {
    for said in [
        "",
        "à dix heures",
        "à 9 h",
        "midi",
        "une heure avant",
        "dix minutes avant midi",
        "dix minutes après le repas",
        "dix minutes à 18 h",
        "dix minutes dans une heure",
        "à 18 h un minuteur de dix minutes",
        "dans une heure, un minuteur de dix minutes",
        "at 6 pm, a timer for ten minutes",
        "dans trois jours",
        "dans 1.500 minutes",
        "dans 5,10 minutes",
        "cinq à dix minutes",
        "2-3 minutes",
        "quelques minutes",
        "toutes les dix minutes",
        "dans zéro minute",
        "dans dix dix minutes",
        "dans 99999 minutes",
        "huit heures moins cinq minutes",
        "ten minutes to six",
        "20 minutes past 4",
        "9 heures du matin",
        "quarrente cinq minutes",
        "la moitié d'une heure",
        "le double de dix minutes",
        "half of ten minutes",
        "2x10 minutes",
        "un vint cinq minutes",
        "dix ou même quinze minutes",
        "dix, je dirais quinze minutes",
        "10 minutes bidule",
        "genre bidule 10 minutes",
        "10 max 15 minutes",
        "5 minutes, 10 max",
        "dix minutes, quinze",
        "une heure, deux maximum",
        "une, 2 minutes",
        "10 minutes d'avance",
        "10 minutes pour les pâtes, en fait 12",
        "10 minutes pour les pâtes, 12 en fait",
        "10 minutes par pizza",
        "deux, trois minutes",
        "une heure et un 15 minutes",
        "10 minutes pour les pâtes plutôt 12",
        "d'ici moins de deux heures",
        "carente 5 minutes",
        "10 minutes par jour",
        "10 minutes pour les pâtes, non plutôt 2 heures",
        "dix voire quinze minutes",
        "10, peut-être 15 minutes",
        "dix, disons quinze minutes",
        "deux, voire trois heures",
        "four to five minutes",
        "la moitié des 10 minutes",
        "10 minutes pour les pâtes, non 12",
        "10 minutes voire 15",
        "45 minutes à une heure",
        "un quart d'heure, vingt minutes",
        "10 minutes pour les pâtes, non 12 minutes",
        "le 15 mars, 10 minutes",
        "d'ici à 18h",
        "dans 2 heures, 12 invités arrivent",
        "2h ou 3h",
        "moins de 2h",
        "deux heures moins le quart",
    ] {
        for timer in [false, true] {
            assert_eq!(read(said, timer), None, "{said}, {timer}");
        }
    }
}

#[test]
fn a_length_nobody_can_count_is_seen() {
    for said in [
        "dans quelques minutes",
        "dans quelques minutes avant de partir",
        "dans 5 à 10 minutes",
        "dans cinq ou dix minutes",
        "dans une poignée de minutes",
        "dans un instant",
        "dans 1.500 minutes",
        "in a few minutes",
        "dans 2h ou 3h",
        "dans 1h ou 2",
        "dans moins de 2h",
        "dans 2h moins le quart",
        "dans l'heure",
        "dans 5, voire 10 minutes",
        "dans la minute",
        "dans quelques h",
        "dans peu de temps",
        "la moitié d'une heure",
        "10 minutes ou plus",
        "toutes les 10 minutes",
        "dans 10 minuuuutes",
        "entre 5 et 10 minutes",
        "10 minutes ou 15",
        "moins de 10 minutes",
        "d'ici moins de deux heures",
    ] {
        for timer in [false, true] {
            assert!(is_unread(said, timer, false), "{said}, {timer}");
        }
    }
    // Beside an hour, for a timer.
    assert!(is_unread("quelques minutes à 18 h", true, true));
    assert!(is_unread("2 à 3 heures", true, true));
    assert!(is_unread("beaucoup de minutes à 18 h", true, true));
    assert!(is_unread("2h moins 5", true, true));
    assert!(!is_unread("jusqu'à huit heures moins cinq", true, true));
    assert!(!is_unread("dix minutes à 18 h", true, true));
    for said in [
        "ce soir s'il te plaît",
        "vers dix heures moins dix",
        "huit heures moins cinq minutes",
        "9 heures 30 minutes du matin",
        "dix minutes après le repas",
        "ten minutes to six",
        "dans la matinée à dix heures",
        "dans l'après-midi",
        "8 h ou 9 h",
        "dans 3 semaines",
        "d'ici 18h",
        "d'ici ce soir 20h",
        "dans mon bureau à 18h",
        "d'ici à 18h",
        "dans l'aprem 16h",
        "dans la journée, 15h",
    ] {
        assert!(!is_unread(said, false, false), "{said}");
    }
}

/// « D'ici 18 h » is on the clock, « d'ici 24 heures » is not.
#[test]
fn a_reminder_counts_the_hours_no_clock_gives() {
    for (said, hours) in [
        ("d'ici 24 heures", 24),
        ("d'ici 48h", 48),
        ("d'ici environ une heure", 1),
        ("d'ici une douzaine d'heures", 12),
    ] {
        assert_eq!(read(said, false), Some(of(hours * 3_600)), "{said}");
    }
}

#[test]
fn every_length_of_a_sentence_is_found() {
    let minutes = |text: &str| -> Vec<u64> {
        let found = lengths(text);
        found.read.iter().map(|at| at.as_secs() / 60).collect()
    };
    assert_eq!(
        minutes("mets 10 minutes pour les œufs et 1h30 pour le rôti"),
        [10, 90]
    );
    assert_eq!(minutes("le four dans 2 heures, 3 invités arrivent"), [120]);
    assert_eq!(minutes("dix minutes, deux heures"), [10, 120]);
    assert_eq!(minutes("deux minuteurs : 5 et 10 minutes"), [5, 10]);
    assert_eq!(minutes("minuteur 10 minutes 30 abdos"), [10]);
    assert_eq!(minutes("les 2 poulets"), [] as [u64; 0]);
    assert!(lengths("dans 5 à 10 minutes").vague);
    assert!(says_from_now("le four dans dix minutes"));
    assert!(!says_from_now("dans la matinée"));
}

#[test]
fn a_length_written_another_way_is_the_one_of_the_request() {
    for (request, said) in [
        (
            "un minuteur d'une dizaine de minutes stp",
            "une dizaine de minutes",
        ),
        ("un minuteur d'une dizaine de minutes", "10 minutes"),
        ("un minuteur de dix minutes", "10 minutes"),
        ("minuteur 10 minutes stp", "un minuteur de 10 minutes"),
        ("minuteur 19 minutes", "dix-neuf minutes"),
        ("minuteur 21 minutes", "vingt et une minutes"),
        ("minuteur 29 minutes", "vingt-neuf minutes"),
        ("un minuteur d'une heure cinq", "1h05"),
        ("minuteur 1,5 heure", "1h30"),
        ("un minuteur d'une heure et demie", "90 minutes"),
        ("un minuteur de trois quarts d'heure", "45 minutes"),
        ("un minuteur de trois quart d'heure", "45 minutes"),
        ("deux dizaines de minutes", "20 minutes"),
        ("set a half hour timer", "30 minutes"),
        ("minuteur diz minutes", "dix minutes"),
        ("minuteur cinc minutes", "cinq minutes"),
        ("minuteur trante minutes", "30 minutes"),
        ("minuteur quarente cinq minutes", "45 minutes"),
        ("minuteur 120 minutes", "2 heures"),
        ("deux minuteurs : 5 et 10 minutes", "5 minutes"),
        ("un de 5 minutes et un de 10 minutes", "5 minutes"),
        ("minuteur 2'30", "2 minutes 30"),
        ("encore une dernière fois dans 10 minutes", "10 minutes"),
        ("non cette fois 5 minutes", "5 minutes"),
        ("un minuteur de 10 minutes et un 20 minutes", "20 minutes"),
        ("10 minutes ou un truc comme ça", "10 minutes"),
        ("10 minutes ou une fois le film fini", "10 minutes"),
        ("dentiste à 15h, 30 minutes avant", "30 minutes avant"),
        ("une heure, trente minutes", "1h30"),
        ("une heure, trente", "1h30"),
        (
            "il est 19 heures, je veux 10 minutes de minuteur",
            "10 minutes",
        ),
        ("10 minutes, 12 œufs", "10 minutes"),
        ("vint et une minutes", "21 minutes"),
        ("minuteur four 10 minutes", "10 minutes"),
        ("minuteur quiche 30 minutes", "30 minutes"),
        ("mets-moi un 10 minutes", "10 minutes"),
        ("pour le vin cinq minutes", "5 minutes"),
        ("rappelle-moi toutes les 10 minutes", "10 minutes"),
        ("minuteur quinz minutes", "quinze minutes"),
        ("un minuteur de dix", "dix minutes"),
        // Unread: the plugin's to refuse.
        ("dans quelques minutes", "quelques minutes"),
    ] {
        assert!(gives(request, said), "{request}: {said}");
    }
}

#[test]
fn a_length_of_another_worth_is_not_the_one_of_the_request() {
    for (request, said) in [
        ("un minuteur d'une dizaine de minutes", "vingt minutes"),
        ("un minuteur d'une dizaine de minutes", "une minute"),
        ("dans un quart d'heure", "une heure"),
        ("dans une demi-heure", "une heure"),
        ("trois quarts d'heure", "trois heures"),
        ("un minuteur de 1h30", "30 minutes"),
        ("une heure et demie", "une heure"),
        ("deux heures et quart", "15 minutes"),
        ("deux heures et quart", "deux heures"),
        ("un minuteur de dix-neuf minutes", "neuf minutes"),
        ("vingt-neuf minutes", "9 minutes"),
        ("un minuteur de 1,5 heure", "5 heures"),
        ("dans 5 à 10 minutes", "10 minutes"),
        ("rappelle-moi dans quelques minutes", "dans 5 minutes"),
        ("un minuteur stp", "10 minutes"),
        ("quarente cinq minutes", "cinq minutes"),
        ("quarrente cinq minutes", "cinq minutes"),
        ("1½ heure", "30 minutes"),
        ("minuteur 1.500 minutes", "1 minute"),
        ("les 5 œufs, 7,8 minutes", "5 minutes"),
        ("45 minutes à une heure", "45 minutes"),
        ("dix voire quinze minutes", "15 minutes"),
        ("deux, trois minutes", "trois minutes"),
        ("une heure, ou deux", "une heure"),
        ("deux heures, moins le quart", "deux heures"),
        ("10 minutes, non 15", "10 minutes"),
        ("10 minutes non 15 minutes", "10 minutes"),
        ("dix euh non quinze minutes", "15 minutes"),
        ("dix, ou plutôt quinze minutes", "15 minutes"),
        ("four or five minutes", "5 minutes"),
        ("four, five minutes", "five minutes"),
        ("cinq minutes, dix maximum", "cinq minutes"),
        ("une heure, deux heures max", "une heure"),
        ("10 minutes, en fait 15 minutes", "10 minutes"),
        ("10 minutes pour les pâtes, non 12", "10 minutes"),
        ("la moitié des 10 minutes", "10 minutes"),
        ("10 minutes par pizza", "10 minutes"),
        ("10 minutes ou une heure", "10 minutes"),
        ("minuteur 7,8 minutes", "8 minutes"),
        ("minuteur un tiers d'heure", "une heure"),
        ("entre 5 et 10 minutes", "10 minutes"),
        ("5 minutes ou 10", "5 minutes"),
        ("dans 2h ou 3h", "dans 2h"),
        ("une heure ou deux", "1 heure"),
        ("deux heures moins le quart", "deux heures"),
    ] {
        assert!(!gives(request, said), "{request}: {said}");
    }
}

#[test]
fn a_timer_is_named_first() {
    for text in [
        "minuteur",
        "un minuteur de dix minutes",
        "timer for the pasta",
        "ten minute timer",
        "petit minuteur",
        "Compte à rebours",
    ] {
        assert!(names_a_timer(text), "{text}");
    }
    assert!(!names_a_timer("acheter un minuteur"));
    assert!(!names_a_timer("les pâtes"));
}
