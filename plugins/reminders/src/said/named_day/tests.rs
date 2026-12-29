use super::{NamedDay, Span, read};

fn date(day: i8, month: Option<i8>, year: Option<i16>) -> NamedDay {
    NamedDay::Date { day, month, year }
}

#[test]
fn a_day_counted_from_today_is_read() {
    for (said, count, span) in [
        ("demain", 1, Span::Days),
        ("Demain matin", 1, Span::Days),
        ("à demain soir stp", 1, Span::Days),
        ("demain après-midi", 1, Span::Days),
        ("tomorrow in the morning", 1, Span::Days),
        ("tomorrow in the late afternoon", 1, Span::Days),
        ("tomorrow in the early morning", 1, Span::Days),
        ("après-demain", 2, Span::Days),
        ("apres demain après-midi", 2, Span::Days),
        ("the day after tomorrow", 2, Span::Days),
        ("hier", -1, Span::Days),
        ("avant-hier", -2, Span::Days),
        ("dans trois jours", 3, Span::Days),
        ("dans 3 jours", 3, Span::Days),
        ("dans neuf jours", 9, Span::Days),
        ("in three days", 3, Span::Days),
        ("dans une semaine", 1, Span::Weeks),
        ("in a week", 1, Span::Weeks),
        ("dans deux mois", 2, Span::Months),
        ("dans un an", 1, Span::Years),
    ] {
        assert_eq!(read(said), Some(NamedDay::FromToday(count, span)), "{said}");
    }
}

#[test]
fn a_day_of_the_month_is_read() {
    for (said, day, month, year) in [
        ("le 3 janvier", 3, Some(1), None),
        ("le trois janvier", 3, Some(1), None),
        ("3 janv", 3, Some(1), None),
        ("au 1er février", 1, Some(2), None),
        ("le premier mars", 1, Some(3), None),
        ("dimanche 3 janvier", 3, Some(1), None),
        ("le 3 janvier 2028", 3, Some(1), Some(2028)),
        ("January 3rd", 3, Some(1), None),
        ("on the 3rd of January 2028", 3, Some(1), Some(2028)),
        ("le 03/01", 3, Some(1), None),
        ("le 3/1/2028", 3, Some(1), Some(2028)),
        ("le 3", 3, None, None),
        ("le 20 sept", 20, Some(9), None),
        ("le 3 fevrier", 3, Some(2), None),
        ("LE 3 FÉV.", 3, Some(2), None),
        ("1er sept 2027", 1, Some(9), Some(2027)),
        ("le vingt sept", 27, None, None),
        ("le 5 octobre", 5, Some(10), None),
    ] {
        assert_eq!(read(said), Some(date(day, month, year)), "{said}");
    }
    assert_eq!(read("ce lundi"), Some(NamedDay::Weekday));
}

#[test]
fn a_doubtful_day_is_not_read() {
    for said in [
        "",
        "3",
        "vendredi 9",
        "vendredi neuf",
        "9 heures",
        "la veille de demain",
        "jeudi en huit",
        "lundi prochain",
        "demain ou lundi",
        "le 32 janvier",
        "le 3 janvier dernier",
        "dans quelques jours",
        "1/3",
        "le 3/13",
        "tous les jours",
        "ce soir",
        "matin",
        "dans trois heures",
        "aujourd'hui",
        "le 3/1/27",
        "le 3 janvier au matin",
        "mar 3",
        "janvier à midi",
    ] {
        assert_eq!(read(said), None, "{said}");
    }
}
