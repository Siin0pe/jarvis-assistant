//! A volume from 0.0 to 1.0, as Windows's and Apple's Core Audio count it.

use crate::volume::{Level, Volume};

/// `level` from 0.0 to 1.0.
#[expect(
    clippy::cast_precision_loss,
    reason = "a level from 0 to 100 is exact in an f32"
)]
pub(crate) fn from_level(level: Level) -> f32 {
    level.percent() as f32 / 100.0
}

/// The volume the system gives as `scalar`, as a whole percent.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to 0..=100 before the cast"
)]
pub(crate) fn to_volume(scalar: f32, muted: bool) -> Volume {
    Volume {
        level: (scalar.clamp(0.0, 1.0) * 100.0).round() as u32,
        muted,
    }
}

#[cfg(test)]
mod tests {
    use super::{Level, from_level, to_volume};

    #[test]
    fn every_level_is_read_back_as_it_was_set() {
        for percent in 0..=100 {
            let level = Level::new(percent).expect("a level");
            assert_eq!(to_volume(from_level(level), false).level, percent);
        }
        assert_eq!(to_volume(1.5, true).level, 100);
    }
}
