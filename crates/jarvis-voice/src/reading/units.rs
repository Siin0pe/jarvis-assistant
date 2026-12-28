//! The units a number may carry, by their symbol, with their names in
//! French and English, singular and plural.

use jarvis_protocol::Lang;

/// A unit as the voice names it.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Unit {
    /// French singular and plural.
    fr: [&'static str; 2],
    /// English singular and plural.
    en: [&'static str; 2],
    /// A French feminine noun: « une heure », « vingt et une minutes ».
    pub(super) feminine: bool,
    /// A currency: « 12,50 € » is « douze euros cinquante ».
    pub(super) money: bool,
}

impl Unit {
    /// The unit's name in `lang`, plural or not.
    pub(super) fn name(&self, lang: Lang, plural: bool) -> &'static str {
        let names = match lang {
            Lang::Fr => self.fr,
            Lang::En => self.en,
        };
        names[usize::from(plural)]
    }
}

const fn unit(fr: [&'static str; 2], en: [&'static str; 2]) -> Unit {
    Unit {
        fr,
        en,
        feminine: false,
        money: false,
    }
}

const fn feminine(fr: [&'static str; 2], en: [&'static str; 2]) -> Unit {
    Unit {
        fr,
        en,
        feminine: true,
        money: false,
    }
}

const fn money(fr: [&'static str; 2], en: [&'static str; 2], feminine: bool) -> Unit {
    Unit {
        fr,
        en,
        feminine,
        money: true,
    }
}

const PERCENT: Unit = unit(["pour cent", "pour cent"], ["percent", "percent"]);
const CELSIUS: Unit = unit(
    ["degré Celsius", "degrés Celsius"],
    ["degree Celsius", "degrees Celsius"],
);
const FAHRENHEIT: Unit = unit(
    ["degré Fahrenheit", "degrés Fahrenheit"],
    ["degree Fahrenheit", "degrees Fahrenheit"],
);
const DEGREE: Unit = unit(["degré", "degrés"], ["degree", "degrees"]);
const EURO: Unit = money(["euro", "euros"], ["euro", "euros"], false);
const DOLLAR: Unit = money(["dollar", "dollars"], ["dollar", "dollars"], false);
const POUND: Unit = money(["livre", "livres"], ["pound", "pounds"], true);
const SPEED: Unit = unit(
    ["kilomètre heure", "kilomètres heure"],
    ["kilometre per hour", "kilometres per hour"],
);
const METRE_PER_SECOND: Unit = unit(
    ["mètre par seconde", "mètres par seconde"],
    ["metre per second", "metres per second"],
);
const KILOMETRE: Unit = unit(["kilomètre", "kilomètres"], ["kilometre", "kilometres"]);
const SQUARE_KILOMETRE: Unit = unit(
    ["kilomètre carré", "kilomètres carrés"],
    ["square kilometre", "square kilometres"],
);
const METRE: Unit = unit(["mètre", "mètres"], ["metre", "metres"]);
const SQUARE_METRE: Unit = unit(
    ["mètre carré", "mètres carrés"],
    ["square metre", "square metres"],
);
const CUBIC_METRE: Unit = unit(
    ["mètre cube", "mètres cubes"],
    ["cubic metre", "cubic metres"],
);
const CENTIMETRE: Unit = unit(["centimètre", "centimètres"], ["centimetre", "centimetres"]);
const MILLIMETRE: Unit = unit(["millimètre", "millimètres"], ["millimetre", "millimetres"]);
const KILOGRAM: Unit = unit(["kilogramme", "kilogrammes"], ["kilogram", "kilograms"]);
const GRAM: Unit = unit(["gramme", "grammes"], ["gram", "grams"]);
const MILLIGRAM: Unit = unit(["milligramme", "milligrammes"], ["milligram", "milligrams"]);
const LITRE: Unit = unit(["litre", "litres"], ["litre", "litres"]);
const MILLILITRE: Unit = unit(["millilitre", "millilitres"], ["millilitre", "millilitres"]);
const CENTILITRE: Unit = unit(["centilitre", "centilitres"], ["centilitre", "centilitres"]);
const HOUR: Unit = feminine(["heure", "heures"], ["hour", "hours"]);
const MINUTE: Unit = feminine(["minute", "minutes"], ["minute", "minutes"]);
const SECOND: Unit = feminine(["seconde", "secondes"], ["second", "seconds"]);
const MILLISECOND: Unit = feminine(
    ["milliseconde", "millisecondes"],
    ["millisecond", "milliseconds"],
);
const TERABYTE: Unit = unit(["téraoctet", "téraoctets"], ["terabyte", "terabytes"]);
const GIGABYTE: Unit = unit(["gigaoctet", "gigaoctets"], ["gigabyte", "gigabytes"]);
const MEGABYTE: Unit = unit(["mégaoctet", "mégaoctets"], ["megabyte", "megabytes"]);
const KILOBYTE: Unit = unit(["kilooctet", "kilooctets"], ["kilobyte", "kilobytes"]);
const GIGAHERTZ: Unit = unit(["gigahertz", "gigahertz"], ["gigahertz", "gigahertz"]);
const MEGAHERTZ: Unit = unit(["mégahertz", "mégahertz"], ["megahertz", "megahertz"]);
const KILOHERTZ: Unit = unit(["kilohertz", "kilohertz"], ["kilohertz", "kilohertz"]);
const HERTZ: Unit = unit(["hertz", "hertz"], ["hertz", "hertz"]);
const KILOWATT_HOUR: Unit = unit(
    ["kilowattheure", "kilowattheures"],
    ["kilowatt-hour", "kilowatt-hours"],
);
const KILOWATT: Unit = unit(["kilowatt", "kilowatts"], ["kilowatt", "kilowatts"]);
const WATT: Unit = unit(["watt", "watts"], ["watt", "watts"]);
const VOLT: Unit = unit(["volt", "volts"], ["volt", "volts"]);

/// Each symbol and its unit. A symbol is matched whole, case included:
/// « m » is a metre, « M » nothing.
static SYMBOLS: &[(&str, &Unit)] = &[
    ("%", &PERCENT),
    ("°C", &CELSIUS),
    ("°F", &FAHRENHEIT),
    ("°", &DEGREE),
    ("€", &EURO),
    ("$", &DOLLAR),
    ("£", &POUND),
    ("km/h", &SPEED),
    ("m/s", &METRE_PER_SECOND),
    ("km", &KILOMETRE),
    ("km²", &SQUARE_KILOMETRE),
    ("m²", &SQUARE_METRE),
    ("m³", &CUBIC_METRE),
    ("m", &METRE),
    ("cm", &CENTIMETRE),
    ("mm", &MILLIMETRE),
    ("kg", &KILOGRAM),
    ("g", &GRAM),
    ("mg", &MILLIGRAM),
    ("l", &LITRE),
    ("L", &LITRE),
    ("ml", &MILLILITRE),
    ("mL", &MILLILITRE),
    ("cl", &CENTILITRE),
    ("h", &HOUR),
    ("min", &MINUTE),
    ("s", &SECOND),
    ("ms", &MILLISECOND),
    ("To", &TERABYTE),
    ("TB", &TERABYTE),
    ("Go", &GIGABYTE),
    ("GB", &GIGABYTE),
    ("Mo", &MEGABYTE),
    ("MB", &MEGABYTE),
    ("Ko", &KILOBYTE),
    ("KB", &KILOBYTE),
    ("GHz", &GIGAHERTZ),
    ("MHz", &MEGAHERTZ),
    ("kHz", &KILOHERTZ),
    ("Hz", &HERTZ),
    ("kWh", &KILOWATT_HOUR),
    ("kW", &KILOWATT),
    ("W", &WATT),
    ("V", &VOLT),
];

/// The unit written `symbol`, if it is one.
pub(super) fn by_symbol(symbol: &str) -> Option<&'static Unit> {
    SYMBOLS
        .iter()
        .find(|(written, _)| *written == symbol)
        .map(|(_, unit)| *unit)
}
