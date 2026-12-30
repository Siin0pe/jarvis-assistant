//! Quantities with a unit: an instant, a duration, a size. Plain numbers on
//! the wire, so `config.toml` and the HUD read them as before, but each has
//! its own type in Rust, so a duration is never passed where an instant or
//! a size in MiB is expected. A leaf: it imports nothing of the crate.

use std::fmt;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

macro_rules! quantity {
    ($(#[$doc:meta])* $name:ident($inner:ty), $unit:literal) => {
        $(#[$doc])*
        #[derive(
            Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize,
            Deserialize, TS,
        )]
        #[ts(export)]
        pub struct $name($inner);

        impl $name {
            /// The quantity of `value` units.
            #[must_use]
            pub const fn new(value: $inner) -> Self {
                Self(value)
            }

            /// The number of units.
            #[must_use]
            pub const fn get(self) -> $inner {
                self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, concat!("{}", $unit), self.0)
            }
        }
    };
}

quantity!(
    /// An instant, in milliseconds since the Unix epoch, on the wall clock.
    Timestamp(u64),
    " ms"
);
quantity!(
    /// A duration, in whole milliseconds.
    Millis(u64),
    " ms"
);
quantity!(
    /// A size in bytes.
    Bytes(u64),
    " B"
);
quantity!(
    /// A size in mebibytes (1 MiB = 1,048,576 bytes), as the GPU's and the
    /// computer's memory are counted.
    Mib(u32),
    " MiB"
);
quantity!(
    /// A size in gibibytes, as a graphics card's memory is sold.
    Gib(u32),
    " GiB"
);

impl Timestamp {
    /// The time from `earlier` to this instant; zero when `earlier` comes
    /// after it, as the wall clock may step back.
    #[must_use]
    pub const fn since(self, earlier: Self) -> Millis {
        Millis(self.0.saturating_sub(earlier.0))
    }

    /// The instant `after` this one, saturating instead of wrapping.
    #[must_use]
    pub const fn plus(self, after: Millis) -> Self {
        Self(self.0.saturating_add(after.0))
    }
}

impl Millis {
    /// Whole milliseconds in `duration`. Saturates at `u64::MAX`, after 584
    /// million years: no conversion can fail.
    #[must_use]
    pub fn of(duration: Duration) -> Self {
        Self(
            duration
                .as_secs()
                .saturating_mul(1000)
                .saturating_add(u64::from(duration.subsec_millis())),
        )
    }

    /// The same duration as a [`Duration`].
    #[must_use]
    pub const fn duration(self) -> Duration {
        Duration::from_millis(self.0)
    }
}

impl Mib {
    /// The same memory in whole GiB, rounded to the nearest: a driver
    /// reserves a little, so a card sold as 16 GiB reports 16,303 MiB.
    #[must_use]
    pub const fn whole_gib(self) -> Gib {
        Gib(self.0.saturating_add(512) / 1024)
    }

    /// The memory left from `self` once `used` is taken; zero when `used`
    /// is more.
    #[must_use]
    pub const fn saturating_sub(self, used: Self) -> Self {
        Self(self.0.saturating_sub(used.0))
    }
}

impl Gib {
    /// The same memory in MiB, saturating instead of wrapping.
    #[must_use]
    pub const fn mib(self) -> Mib {
        Mib(self.0.saturating_mul(1024))
    }
}

impl Bytes {
    /// The same size in MiB, rounded up: a file a few bytes past a limit is
    /// past it. Saturates at `u32::MAX` MiB, 4 PiB.
    #[must_use]
    pub fn mib_rounded_up(self) -> Mib {
        Mib(u32::try_from(self.0.div_ceil(1 << 20)).unwrap_or(u32::MAX))
    }

    /// The bytes left from `self` once `done` are counted; zero when `done`
    /// is more.
    #[must_use]
    pub const fn saturating_sub(self, done: Self) -> Self {
        Self(self.0.saturating_sub(done.0))
    }
}

/// A sum of sizes saturates instead of wrapping.
impl std::ops::Add for Bytes {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self(self.0.saturating_add(other.0))
    }
}

impl std::ops::AddAssign for Bytes {
    fn add_assign(&mut self, other: Self) {
        *self = *self + other;
    }
}

impl std::iter::Sum for Bytes {
    fn sum<I: Iterator<Item = Self>>(sizes: I) -> Self {
        sizes.fold(Self(0), |total, size| total + size)
    }
}

impl From<Duration> for Millis {
    fn from(duration: Duration) -> Self {
        Self::of(duration)
    }
}

#[cfg(test)]
mod tests {
    use super::{Bytes, Duration, Gib, Mib, Millis, Timestamp};

    #[test]
    fn a_quantity_is_a_plain_number_on_the_wire() {
        let at = Timestamp::new(1_765_000_000_000);
        assert_eq!(
            serde_json::to_value(at).unwrap(),
            serde_json::json!(1_765_000_000_000_u64)
        );
        assert_eq!(
            serde_json::from_value::<Mib>(serde_json::json!(8192)).unwrap(),
            Mib::new(8192)
        );
    }

    #[test]
    fn the_time_between_two_instants_never_goes_below_zero() {
        let earlier = Timestamp::new(1_000);
        let later = Timestamp::new(1_250);
        assert_eq!(later.since(earlier), Millis::new(250));
        assert_eq!(earlier.since(later), Millis::new(0));
        assert_eq!(earlier.plus(Millis::new(250)), later);
        assert_eq!(
            Timestamp::new(u64::MAX).plus(Millis::new(1)),
            Timestamp::new(u64::MAX)
        );
    }

    #[test]
    fn a_duration_counts_whole_milliseconds_and_saturates() {
        assert_eq!(
            Millis::of(Duration::from_micros(1_500_999)),
            Millis::new(1_500)
        );
        assert_eq!(Millis::of(Duration::MAX), Millis::new(u64::MAX));
        assert_eq!(Millis::new(1_500).duration(), Duration::from_millis(1_500));
    }

    #[test]
    fn a_card_counts_in_whole_gib_rounded_to_the_nearest() {
        assert_eq!(Mib::new(16_303).whole_gib(), Gib::new(16));
        assert_eq!(Mib::new(3_583).whole_gib(), Gib::new(3));
        assert_eq!(Gib::new(4).mib(), Mib::new(4_096));
        assert_eq!(Mib::new(1_000).saturating_sub(Mib::new(1_024)), Mib::new(0));
    }

    #[test]
    fn sizes_add_up_without_wrapping() {
        let sizes = [Bytes::new(3), Bytes::new(4)];
        assert_eq!(sizes.into_iter().sum::<Bytes>(), Bytes::new(7));
        assert_eq!(Bytes::new(u64::MAX) + Bytes::new(1), Bytes::new(u64::MAX));
        assert_eq!(Bytes::new(3).saturating_sub(Bytes::new(4)), Bytes::new(0));
        assert_eq!(Bytes::new((1 << 20) + 1).mib_rounded_up(), Mib::new(2));
        assert_eq!(Bytes::new(1 << 20).mib_rounded_up(), Mib::new(1));
    }

    #[test]
    fn a_quantity_shows_its_unit() {
        assert_eq!(Mib::new(512).to_string(), "512 MiB");
        assert_eq!(Millis::new(800).to_string(), "800 ms");
    }
}
