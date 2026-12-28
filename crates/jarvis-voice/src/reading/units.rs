//! The units a number may carry, by their symbol. Their names in each
//! language live in the language's module.

/// A unit as the voice names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Unit {
    Percent,
    Celsius,
    Fahrenheit,
    Degree,
    Euro,
    Dollar,
    Pound,
    Speed,
    MetrePerSecond,
    Kilometre,
    SquareKilometre,
    Metre,
    SquareMetre,
    CubicMetre,
    Centimetre,
    Millimetre,
    Kilogram,
    Gram,
    Milligram,
    Litre,
    Millilitre,
    Centilitre,
    Hour,
    Minute,
    Second,
    Millisecond,
    Terabyte,
    Gigabyte,
    Megabyte,
    Kilobyte,
    Gigahertz,
    Megahertz,
    Kilohertz,
    Hertz,
    KilowattHour,
    Kilowatt,
    Watt,
    Volt,
}

impl Unit {
    /// A currency: « 12,50 € » is « douze euros cinquante ».
    pub(super) const fn money(self) -> bool {
        matches!(self, Self::Euro | Self::Dollar | Self::Pound)
    }
}

/// Each symbol and its unit. A symbol is matched whole, case included:
/// « m » is a metre, « M » nothing.
static SYMBOLS: &[(&str, Unit)] = &[
    ("%", Unit::Percent),
    ("°C", Unit::Celsius),
    ("°F", Unit::Fahrenheit),
    ("°", Unit::Degree),
    ("€", Unit::Euro),
    ("$", Unit::Dollar),
    ("£", Unit::Pound),
    ("km/h", Unit::Speed),
    ("m/s", Unit::MetrePerSecond),
    ("km", Unit::Kilometre),
    ("km²", Unit::SquareKilometre),
    ("m²", Unit::SquareMetre),
    ("m³", Unit::CubicMetre),
    ("m", Unit::Metre),
    ("cm", Unit::Centimetre),
    ("mm", Unit::Millimetre),
    ("kg", Unit::Kilogram),
    ("g", Unit::Gram),
    ("mg", Unit::Milligram),
    ("l", Unit::Litre),
    ("L", Unit::Litre),
    ("ml", Unit::Millilitre),
    ("mL", Unit::Millilitre),
    ("cl", Unit::Centilitre),
    ("h", Unit::Hour),
    ("min", Unit::Minute),
    ("s", Unit::Second),
    ("ms", Unit::Millisecond),
    ("To", Unit::Terabyte),
    ("TB", Unit::Terabyte),
    ("Go", Unit::Gigabyte),
    ("GB", Unit::Gigabyte),
    ("Mo", Unit::Megabyte),
    ("MB", Unit::Megabyte),
    ("Ko", Unit::Kilobyte),
    ("KB", Unit::Kilobyte),
    ("GHz", Unit::Gigahertz),
    ("MHz", Unit::Megahertz),
    ("kHz", Unit::Kilohertz),
    ("Hz", Unit::Hertz),
    ("kWh", Unit::KilowattHour),
    ("kW", Unit::Kilowatt),
    ("W", Unit::Watt),
    ("V", Unit::Volt),
];

/// The unit written `symbol`, if it is one.
pub(super) fn by_symbol(symbol: &str) -> Option<Unit> {
    SYMBOLS
        .iter()
        .find(|(written, _)| *written == symbol)
        .map(|(_, unit)| *unit)
}
