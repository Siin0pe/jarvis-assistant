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

impl From<Duration> for Millis {
    fn from(duration: Duration) -> Self {
        Self::of(duration)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn a_quantity_shows_its_unit() {
        assert_eq!(Mib::new(512).to_string(), "512 MiB");
        assert_eq!(Millis::new(800).to_string(), "800 ms");
    }
}
