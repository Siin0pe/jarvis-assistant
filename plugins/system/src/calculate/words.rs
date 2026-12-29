//! The words the model writes in a calculation, and the symbols `calculette`
//! reads: it knows no language, only the SI, ISO and UCUM ones.

use calculette::Words;

/// English, which the model is asked for, and the French it copies.
#[rustfmt::skip]
pub(super) const WORDS: &Words<'static> = &[
    ("plus", "+"), ("minus", "-"), ("moins", "-"), ("times", "*"), ("fois", "*"), ("x", "*"),
    ("multiplied by", "*"), ("multiplié par", "*"), ("divided by", "/"), ("divisé par", "/"),
    ("per", "/"), ("par", "/"), ("modulo", "mod"),
    ("percent", "%"), ("% of", "% ·"), ("percent of", "% ·"), ("% de", "% ·"), ("% du", "% ·"), ("% des", "% ·"),
    ("square root of", "sqrt"), ("racine carrée de", "sqrt"), ("racine de", "sqrt"), ("racine", "sqrt"),
    ("asin", "arcsin"), ("acos", "arccos"), ("atan", "arctan"),
    // The key of a calculator: base 10.
    ("log", "lg"),
    ("thousand", "e3"), ("mille", "e3"), ("million", "e6"), ("millions", "e6"),
    ("billion", "e9"), ("milliard", "e9"), ("milliards", "e9"),

    ("to", "→"), ("into", "→"), ("as", "→"), ("en", "→"), ("vers", "→"), ("until", "→"), ("à", "→"),
    ("from", ""), ("de", ""),
    ("to fraction", "→ /"), ("to a fraction", "→ /"), ("en fraction", "→ /"),
    ("to 0 dp", "→ 1"), ("to 1 dp", "→ 0.1"), ("to 2 dp", "→ 0.01"), ("to 3 dp", "→ 0.001"),
    ("to 4 dp", "→ 0.0001"), ("to 5 dp", "→ 0.00001"), ("to 6 dp", "→ 0.000001"),

    ("noon", "12:00"), ("midi", "12:00"), ("midnight", "0:00"), ("minuit", "0:00"),
    ("second", "s"), ("seconds", "s"), ("seconde", "s"), ("secondes", "s"), ("sec", "s"),
    ("minute", "min"), ("minutes", "min"), ("mins", "min"),
    ("hour", "h"), ("hours", "h"), ("heure", "h"), ("heures", "h"), ("hr", "h"), ("hrs", "h"),
    ("day", "d"), ("days", "d"), ("jour", "d"), ("jours", "d"), ("j", "d"),
    ("week", "wk"), ("weeks", "wk"), ("semaine", "wk"), ("semaines", "wk"),

    ("metre", "m"), ("metres", "m"), ("meter", "m"), ("meters", "m"), ("mètre", "m"), ("mètres", "m"),
    ("kilometre", "km"), ("kilometres", "km"), ("kilometer", "km"), ("kilometers", "km"),
    ("kilomètre", "km"), ("kilomètres", "km"),
    ("centimetre", "cm"), ("centimetres", "cm"), ("centimeter", "cm"), ("centimeters", "cm"),
    ("centimètre", "cm"), ("centimètres", "cm"),
    ("millimetre", "mm"), ("millimetres", "mm"), ("millimeter", "mm"), ("millimeters", "mm"),
    ("millimètre", "mm"), ("millimètres", "mm"),
    ("inch", "in"), ("inches", "in"), ("pouce", "in"), ("pouces", "in"),
    ("foot", "ft"), ("feet", "ft"), ("pied", "ft"), ("pieds", "ft"),
    ("yard", "yd"), ("yards", "yd"), ("mile", "mi"), ("miles", "mi"), ("nautical miles", "nmi"),
    ("mph", "mi/h"), ("kmh", "km/h"), ("kph", "km/h"), ("knot", "kn"), ("knots", "kn"), ("nœuds", "kn"),
    ("acre", "ac"), ("acres", "ac"), ("hectare", "ha"), ("hectares", "ha"),

    ("gram", "g"), ("grams", "g"), ("gramme", "g"), ("grammes", "g"),
    ("kilo", "kg"), ("kilos", "kg"), ("kilogram", "kg"), ("kilograms", "kg"),
    ("kilogramme", "kg"), ("kilogrammes", "kg"),
    ("ton", "t"), ("tons", "t"), ("tonne", "t"), ("tonnes", "t"),
    ("pound", "lb"), ("pounds", "lb"), ("lbs", "lb"), ("livre", "lb"), ("livres", "lb"),
    ("ounce", "oz"), ("ounces", "oz"), ("once", "oz"), ("onces", "oz"),

    ("litre", "L"), ("litres", "L"), ("liter", "L"), ("liters", "L"),
    ("centilitre", "cL"), ("centilitres", "cL"), ("centiliter", "cL"), ("centiliters", "cL"),
    ("millilitre", "mL"), ("millilitres", "mL"), ("milliliter", "mL"), ("milliliters", "mL"),
    ("gallon", "gal_us"), ("gallons", "gal_us"), ("gal", "gal_us"),
    ("pint", "pt_us"), ("pints", "pt_us"), ("pinte", "pt_us"), ("pintes", "pt_us"),
    ("cup", "cup_us"), ("cups", "cup_us"), ("US cup", "cup_us"), ("US cups", "cup_us"),
    ("tasse", "cup_us"), ("tasses", "cup_us"),
    ("tablespoon", "tbs_us"), ("tablespoons", "tbs_us"), ("tbsp", "tbs_us"),
    ("teaspoon", "tsp_us"), ("teaspoons", "tsp_us"), ("tsp", "tsp_us"),
    ("fl oz", "foz_us"), ("fluid ounce", "foz_us"), ("fluid ounces", "foz_us"),

    ("degree", "°"), ("degrees", "°"), ("degré", "°"), ("degrés", "°"),
    ("radian", "rad"), ("radians", "rad"),
    ("C", "°C"), ("F", "°F"), ("celsius", "°C"), ("fahrenheit", "°F"), ("kelvin", "K"),
    ("degrees celsius", "°C"), ("degrees fahrenheit", "°F"),
    ("degrés celsius", "°C"), ("degrés fahrenheit", "°F"),
    ("calories", "cal"), ("watts", "W"), ("joules", "J"), ("volts", "V"), ("amps", "A"),
    ("bits", "bit"), ("byte", "B"), ("bytes", "B"), ("octet", "B"), ("octets", "B"),
    ("Ko", "kB"), ("Mo", "MB"), ("Go", "GB"),

    ("€", "EUR"), ("euro", "EUR"), ("euros", "EUR"),
    ("$", "USD"), ("dollar", "USD"), ("dollars", "USD"), ("£", "GBP"),
];
