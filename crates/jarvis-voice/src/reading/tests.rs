use jarvis_protocol::Lang;

use super::{roman, spoken};

fn fr(text: &str) -> String {
    spoken(text, Lang::Fr)
}

fn en(text: &str) -> String {
    spoken(text, Lang::En)
}

#[test]
fn a_sovereign_s_numeral_is_read_after_the_name() {
    assert_eq!(
        fr("Louis XIV a régné longtemps."),
        "Louis quatorze a régné longtemps."
    );
    assert_eq!(
        fr("Napoléon Ier et Élisabeth II."),
        "Napoléon premier et Élisabeth deux."
    );
    assert_eq!(
        en("Louis XIV ruled France."),
        "Louis the fourteenth ruled France."
    );
    assert_eq!(
        en("Henry VIII had six wives."),
        "Henry the eighth had six wives."
    );
    assert_eq!(en("Elizabeth I."), "Elizabeth the first.");
}

#[test]
fn a_lone_letter_is_a_numeral_only_after_a_reigning_name() {
    for text in [
        "Monsieur X est arrivé.",
        "La génération X.",
        "Génération X.",
        "Les Rayons X.",
        "Installe Windows X.",
        "Voici V.",
    ] {
        assert_eq!(fr(text), text);
    }
    for text in ["I met Malcolm X.", "Generation X."] {
        assert_eq!(en(text), text);
    }
    assert_eq!(fr("Charles X abdiqua."), "Charles dix abdiqua.");
    assert_eq!(fr("Le pape Pie V."), "Le pape Pie cinq.");
    assert_eq!(en("Pope Leo X."), "Pope Leo the tenth.");
    assert_eq!(fr("Le roi Harald V."), "Le roi Harald cinq.");
    assert_eq!(fr("Édouard V disparut."), "Édouard cinq disparut.");
    assert_eq!(fr("Juan Carlos I abdiqua."), "Juan Carlos premier abdiqua.");
    assert_eq!(en("King Frederik X."), "King Frederik the tenth.");
}

#[test]
fn a_roman_ordinal_is_read_with_its_suffix() {
    assert_eq!(fr("Le XXe siècle."), "Le vingtième siècle.");
    assert_eq!(fr("Au XIXe siècle."), "Au dix-neuvième siècle.");
    assert_eq!(
        fr("La Ve République date de 1958."),
        "La cinquième République date de mille neuf cent cinquante-huit."
    );
}

#[test]
fn a_roman_numeral_after_a_keyword_is_a_number() {
    assert_eq!(
        fr("Relis le chapitre IV, puis le tome XII."),
        "Relis le chapitre quatre, puis le tome douze."
    );
    assert_eq!(
        en("World War II ended in 1945."),
        "World War two ended in nineteen forty-five."
    );
}

#[test]
fn capitals_that_only_look_like_numerals_stay_words() {
    for text in [
        "Le chat dort.",
        "Ces livres sont à moi.",
        "Prends une prise type C.",
        "Mme Durand arrive.",
    ] {
        assert_eq!(fr(text), text);
    }
    for text in ["Then I went home.", "Washington DC is far.", "It works."] {
        assert_eq!(en(text), text);
    }
}

#[test]
fn ordinals_are_read_in_words() {
    assert_eq!(fr("Le 1er janvier."), "Le premier janvier.");
    assert_eq!(fr("La 1ere place."), "La première place.");
    assert_eq!(fr("La 3ième place."), "La troisième place.");
    assert_eq!(en("The 21st century."), "The twenty-first century.");
}

#[test]
fn times_are_read_in_words() {
    assert_eq!(
        fr("Rendez-vous à 14h30."),
        "Rendez-vous à quatorze heures trente."
    );
    assert_eq!(fr("Rendez-vous à 1 h 05."), "Rendez-vous à une heure cinq.");
    assert_eq!(fr("Il part à 21 h."), "Il part à vingt et une heures.");
    assert_eq!(en("Meet me at 2:30 pm."), "Meet me at two thirty p m.");
    assert_eq!(
        en("The train leaves at 14:05."),
        "The train leaves at fourteen oh five."
    );
    assert_eq!(en("It is 3 pm."), "It is three p m.");
}

#[test]
fn dates_are_read_in_words() {
    assert_eq!(
        fr("Le 13/12/2026, tout est prêt."),
        "Le treize décembre deux mille vingt-six, tout est prêt."
    );
    assert_eq!(
        fr("Le 13/12, tout est prêt."),
        "Le treize décembre, tout est prêt."
    );
    assert_eq!(
        fr("Le 13/12/26, tout est prêt."),
        "Le treize décembre deux mille vingt-six, tout est prêt."
    );
    assert_eq!(
        fr("Le rapport 3/4 est prêt."),
        "Le rapport trois/quatre est prêt."
    );
    assert_eq!(
        en("On 2026-12-13, we ship."),
        "On December thirteenth twenty twenty-six, we ship."
    );
    assert_eq!(
        en("The 1990s were loud."),
        "The nineteen nineties were loud."
    );
}

#[test]
fn units_are_read_with_their_number() {
    assert_eq!(
        fr("Le trajet fait 12,5 km, soit 21 minutes."),
        "Le trajet fait douze virgule cinq kilomètres, soit vingt et une minutes."
    );
    assert_eq!(
        fr("Ça coûte 12,50 €, soit 30 % de moins."),
        "Ça coûte douze euros cinquante, soit trente pour cent de moins."
    );
    assert_eq!(fr("Il fait -5 °C."), "Il fait moins cinq degrés Celsius.");
    assert_eq!(en("It costs $12.50."), "It costs twelve dollars fifty.");
    assert_eq!(en("Speed: 90 km/h."), "Speed: ninety kilometres per hour.");
    assert_eq!(en("It weighs 1 kg."), "It weighs one kilogram.");
    assert_eq!(en("Wait 1.5 s."), "Wait one point five seconds.");
    assert_eq!(
        fr("Le salon fait 50 m²."),
        "Le salon fait cinquante mètres carrés."
    );
    assert_eq!(fr("Le vase fait 5 m³."), "Le vase fait cinq mètres cubes.");
    assert_eq!(
        fr("Le parc fait 12 km²."),
        "Le parc fait douze kilomètres carrés."
    );
}

#[test]
fn a_french_count_agrees_with_its_feminine_noun() {
    for (text, said) in [
        ("1 alarme", "une alarme"),
        ("1 journée", "une journée"),
        ("1 réunion", "une réunion"),
        ("1 réponse", "une réponse"),
        ("1 photo", "une photo"),
        ("1 chanson", "une chanson"),
        ("1 recette", "une recette"),
        ("1 tasse", "une tasse"),
        ("1 cuillère", "une cuillère"),
    ] {
        assert_eq!(fr(text), said);
    }
}

#[test]
fn thousands_grouped_by_spaces_are_one_number() {
    assert_eq!(fr("Ça coûte 1 000 €."), "Ça coûte mille euros.");
    assert_eq!(fr("12 000 habitants."), "douze mille habitants.");
    assert_eq!(en("About 1 000 000 people."), "About one million people.");
}

#[test]
fn a_space_between_two_numbers_stays() {
    assert_eq!(
        fr("En 2025 300 personnes."),
        "En deux mille vingt-cinq trois cents personnes."
    );
    assert_eq!(fr("06 123"), "zéro six cent vingt-trois");
    assert_eq!(
        fr("À 10:30 100 personnes."),
        "À dix heures trente cent personnes."
    );
}

#[test]
fn a_time_a_date_a_phone_number_or_a_model_name_is_not_thousands() {
    assert_eq!(
        fr("À 14 h 30 200 personnes."),
        "À quatorze heures trente deux cents personnes."
    );
    assert_eq!(
        fr("Le 2026-12-13 150 personnes."),
        "Le treize décembre deux mille vingt-six cent cinquante personnes."
    );
    assert_eq!(
        fr("06 123 456"),
        "zéro six cent vingt-trois quatre cent cinquante-six"
    );
    assert!(!fr("0 800 123 456").contains("milli"));
    assert!(!fr("+33 612 345 678").contains("milli"));
    assert!(!fr("Un Ryzen 9 950X.").contains("mille"));
}

#[test]
fn thousands_stay_grouped_after_a_time_a_score_or_against_a_unit() {
    assert!(fr("En 48 h 50 000 ventes.").contains("cinquante mille"));
    assert!(fr("Après le 3-0 10 000 supporters.").contains("dix mille"));
    assert!(fr("Une alimentation de 1 500W.").contains("mille cinq cents"));
}

#[test]
fn a_french_decimal_point_is_read_as_a_comma() {
    assert_eq!(
        fr("Il fait 21.5 °C."),
        "Il fait vingt et un virgule cinq degrés Celsius."
    );
    assert_eq!(fr("Pi vaut 3.14."), "Pi vaut trois virgule quatorze.");
}

#[test]
fn numbers_joined_by_several_dots_stay_apart() {
    assert_eq!(
        fr("192.168.1.1"),
        "cent quatre-vingt-douze.cent soixante-huit.un.un"
    );
    assert_eq!(
        en("192.168.1.1"),
        "one hundred ninety-two.one hundred sixty-eight.one.one"
    );
    assert_eq!(fr("1.000.000 €"), "un million euros");
    assert_eq!(
        fr("192.168.100.200"),
        "cent quatre-vingt-douze.cent soixante-huit.cent.deux cents"
    );
    assert_eq!(fr("1.000.000.000 €"), "un milliard euros");
}

#[test]
fn numbers_against_letters_are_read_apart() {
    assert_eq!(
        fr("Un fichier MP3 en 4K."),
        "Un fichier MP trois en quatre K."
    );
    assert_eq!(fr("Le code est 007."), "Le code est zéro zéro sept.");
}

#[test]
fn a_long_run_from_zero_or_a_plus_is_read_by_pairs() {
    assert_eq!(
        fr("Appelle le 0612345678."),
        "Appelle le zéro six, douze, trente-quatre, cinquante-six, soixante-dix-huit."
    );
    assert_eq!(
        fr("+33612345678"),
        "+trente-trois, six, douze, trente-quatre, cinquante-six, soixante-dix-huit"
    );
    assert_eq!(
        en("0612345678"),
        "zero six, twelve, thirty-four, fifty-six, seventy-eight"
    );
}

#[test]
fn an_amount_or_a_short_run_stays_a_number() {
    assert_eq!(fr("1000000000"), "un milliard");
    assert_eq!(fr("+10000000"), "+dix millions");
    assert_eq!(fr("+1.000.000.000"), "+un milliard");
    assert!(!fr("500000000+500000000").contains(','));
    assert!(!fr("06123456").contains(','));
}

#[test]
fn only_canonical_roman_numerals_have_a_value() {
    assert_eq!(roman::value("XIV"), Some(14));
    assert_eq!(roman::value("MCMXCIV"), Some(1994));
    assert_eq!(roman::value("IIII"), None);
    assert_eq!(roman::value("IC"), None);
    assert_eq!(roman::value("Le"), None);
}

#[test]
fn a_keyword_of_the_other_language_still_makes_a_number() {
    assert_eq!(en("Section IV"), "Section four");
    assert_eq!(fr("Le chapter IV."), "Le chapter quatre.");
}
