//! A battery's state, whatever the system.

use std::fmt;

/// A battery's state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Battery {
    /// The charge, from 0 to 100, when the system knows it.
    pub percent: Option<u8>,
    /// Whether the computer is on mains power, when the system knows it.
    pub plugged: Option<bool>,
}

impl fmt::Display for Battery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Battery: ")?;
        match self.percent {
            Some(percent) => write!(f, "{percent} %")?,
            None => f.write_str("charge unknown")?,
        }
        match self.plugged {
            Some(true) => f.write_str(", plugged in"),
            Some(false) => f.write_str(", on battery"),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Battery;

    #[test]
    fn a_battery_says_its_charge_and_its_power() {
        let full = Battery {
            percent: Some(80),
            plugged: Some(true),
        };
        assert_eq!(full.to_string(), "Battery: 80 %, plugged in");
        let unknown = Battery {
            percent: None,
            plugged: None,
        };
        assert_eq!(unknown.to_string(), "Battery: charge unknown");
    }
}
