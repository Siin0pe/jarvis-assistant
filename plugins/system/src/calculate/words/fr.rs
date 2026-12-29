//! The French words of a calculation, as the model copies them.

use calculette::Words;

#[rustfmt::skip]
pub(super) const WORDS: &Words<'static> = &[
    ("moins", "-"), ("fois", "*"), ("multiplié par", "*"), ("divisé par", "/"), ("par", "/"),
    ("% de", "% ·"), ("% du", "% ·"), ("% des", "% ·"), ("racine carrée de", "sqrt"),
    ("racine de", "sqrt"), ("racine", "sqrt"), ("mille", "e3"), ("milliard", "e9"),
    ("milliards", "e9"), ("en", "→"), ("vers", "→"), ("à", "→"), ("de", ""), ("en fraction", "→ /"),
    ("midi", "12:00"), ("minuit", "0:00"), ("seconde", "s"), ("secondes", "s"), ("heure", "h"),
    ("heures", "h"), ("jour", "d"), ("jours", "d"), ("j", "d"), ("semaine", "wk"),
    ("semaines", "wk"), ("mètre", "m"), ("mètres", "m"), ("kilomètre", "km"), ("kilomètres", "km"),
    ("centimètre", "cm"), ("centimètres", "cm"), ("millimètre", "mm"), ("millimètres", "mm"),
    ("pouce", "in"), ("pouces", "in"), ("pied", "ft"), ("pieds", "ft"), ("nœuds", "kn"),
    ("gramme", "g"), ("grammes", "g"), ("kilogramme", "kg"), ("kilogrammes", "kg"), ("tonne", "t"),
    ("tonnes", "t"), ("livre", "lb"), ("livres", "lb"), ("once", "oz"), ("onces", "oz"),
    ("pinte", "pt_us"), ("pintes", "pt_us"), ("tasse", "cup_us"), ("tasses", "cup_us"),
    ("degré", "°"), ("degrés", "°"), ("degrés celsius", "°C"), ("degrés fahrenheit", "°F"),
    ("octet", "B"), ("octets", "B"), ("Ko", "kB"), ("Mo", "MB"), ("Go", "GB"),
];
