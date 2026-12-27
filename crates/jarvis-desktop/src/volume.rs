//! A volume asked for and a volume read, whatever the system.

use std::fmt;

/// The highest volume that can be asked for, in percent.
const LEVEL_MAX: u32 = 100;

/// A volume to set, from 0 to 100 percent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Level(u32);

impl Level {
    /// `percent` as a level, `None` over 100.
    #[must_use]
    pub fn new(percent: u32) -> Option<Self> {
        (percent <= LEVEL_MAX).then_some(Self(percent))
    }

    /// The level, in percent.
    #[must_use]
    pub fn percent(self) -> u32 {
        self.0
    }

    /// Whether the level is 0: the one that leaves a muted output muted.
    pub(crate) fn is_silent(self) -> bool {
        self.0 == 0
    }
}

/// The default output's volume.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Volume {
    /// The level, in percent; over 100 where the system amplifies the sound.
    pub level: u32,
    /// Whether the output is muted.
    pub muted: bool,
}

impl fmt::Display for Volume {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} %", self.level)?;
        if self.muted {
            f.write_str(", muted")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Level, Volume};

    #[test]
    fn a_volume_says_its_level_and_its_mute() {
        let volume = |muted| Volume { level: 40, muted }.to_string();
        assert_eq!(volume(true), "40 %, muted");
        assert_eq!(volume(false), "40 %");
    }

    #[test]
    fn a_level_is_at_most_100() {
        assert_eq!(Level::new(101), None);
        assert_eq!(Level::new(100).map(Level::percent), Some(100));
    }
}
