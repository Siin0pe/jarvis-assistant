//! The English words of a calculation, which the model is asked for, with
//! the signs and abbreviations.

use calculette::Words;

#[rustfmt::skip]
pub(super) const WORDS: &Words<'static> = &[
    ("plus", "+"), ("minus", "-"), ("times", "*"), ("x", "*"), ("multiplied by", "*"),
    ("divided by", "/"), ("per", "/"), ("modulo", "mod"), ("percent", "%"), ("% of", "% ·"),
    ("percent of", "% ·"), ("square root of", "sqrt"), ("asin", "arcsin"), ("acos", "arccos"),
    ("atan", "arctan"), ("log", "lg"), ("thousand", "e3"), ("million", "e6"), ("millions", "e6"),
    ("billion", "e9"), ("to", "→"), ("into", "→"), ("as", "→"), ("until", "→"), ("from", ""),
    ("to fraction", "→ /"), ("to a fraction", "→ /"), ("to 0 dp", "→ 1"), ("to 1 dp", "→ 0.1"),
    ("to 2 dp", "→ 0.01"), ("to 3 dp", "→ 0.001"), ("to 4 dp", "→ 0.0001"),
    ("to 5 dp", "→ 0.00001"), ("to 6 dp", "→ 0.000001"), ("noon", "12:00"), ("midnight", "0:00"),
    ("second", "s"), ("seconds", "s"), ("sec", "s"), ("minute", "min"), ("minutes", "min"),
    ("mins", "min"), ("hour", "h"), ("hours", "h"), ("hr", "h"), ("hrs", "h"), ("day", "d"),
    ("days", "d"), ("week", "wk"), ("weeks", "wk"), ("metre", "m"), ("metres", "m"), ("meter", "m"),
    ("meters", "m"), ("kilometre", "km"), ("kilometres", "km"), ("kilometer", "km"),
    ("kilometers", "km"), ("centimetre", "cm"), ("centimetres", "cm"), ("centimeter", "cm"),
    ("centimeters", "cm"), ("millimetre", "mm"), ("millimetres", "mm"), ("millimeter", "mm"),
    ("millimeters", "mm"), ("inch", "in"), ("inches", "in"), ("foot", "ft"), ("feet", "ft"),
    ("yard", "yd"), ("yards", "yd"), ("mile", "mi"), ("miles", "mi"), ("nautical miles", "nmi"),
    ("mph", "mi/h"), ("kmh", "km/h"), ("kph", "km/h"), ("knot", "kn"), ("knots", "kn"),
    ("acre", "ac"), ("acres", "ac"), ("hectare", "ha"), ("hectares", "ha"), ("gram", "g"),
    ("grams", "g"), ("kilo", "kg"), ("kilos", "kg"), ("kilogram", "kg"), ("kilograms", "kg"),
    ("ton", "t"), ("tons", "t"), ("pound", "lb"), ("pounds", "lb"), ("lbs", "lb"), ("ounce", "oz"),
    ("ounces", "oz"), ("litre", "L"), ("litres", "L"), ("liter", "L"), ("liters", "L"),
    ("centilitre", "cL"), ("centilitres", "cL"), ("centiliter", "cL"), ("centiliters", "cL"),
    ("millilitre", "mL"), ("millilitres", "mL"), ("milliliter", "mL"), ("milliliters", "mL"),
    ("gallon", "gal_us"), ("gallons", "gal_us"), ("gal", "gal_us"), ("pint", "pt_us"),
    ("pints", "pt_us"), ("cup", "cup_us"), ("cups", "cup_us"), ("US cup", "cup_us"),
    ("US cups", "cup_us"), ("tablespoon", "tbs_us"), ("tablespoons", "tbs_us"), ("tbsp", "tbs_us"),
    ("teaspoon", "tsp_us"), ("teaspoons", "tsp_us"), ("tsp", "tsp_us"), ("fl oz", "foz_us"),
    ("fluid ounce", "foz_us"), ("fluid ounces", "foz_us"), ("degree", "°"), ("degrees", "°"),
    ("radian", "rad"), ("radians", "rad"), ("C", "°C"), ("F", "°F"), ("celsius", "°C"),
    ("fahrenheit", "°F"), ("kelvin", "K"), ("degrees celsius", "°C"), ("degrees fahrenheit", "°F"),
    ("calories", "cal"), ("watts", "W"), ("joules", "J"), ("volts", "V"), ("amps", "A"),
    ("bits", "bit"), ("byte", "B"), ("bytes", "B"), ("€", "EUR"), ("euro", "EUR"), ("euros", "EUR"),
    ("$", "USD"), ("dollar", "USD"), ("dollars", "USD"), ("£", "GBP"),
];
