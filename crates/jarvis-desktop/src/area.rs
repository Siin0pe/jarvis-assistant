//! How much of a screen a window hides.

/// An area of the desktop, in the system's units: left, top, right, bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Area {
    pub(crate) left: i32,
    pub(crate) top: i32,
    pub(crate) right: i32,
    pub(crate) bottom: i32,
}

impl Area {
    /// Percentage of a screen a window covers to hide it, proposed: a
    /// maximized window covers all of it, and what a strip of a tenth still
    /// shows is not what the user is asking about.
    const COVERING_PERCENT: i64 = 90;

    /// Whether this window's area hides `screen`, both read the same way.
    pub(crate) fn covers(self, screen: Self) -> bool {
        let shared = Self {
            left: self.left.max(screen.left),
            top: self.top.max(screen.top),
            right: self.right.min(screen.right),
            bottom: self.bottom.min(screen.bottom),
        };
        let whole = screen.size();
        whole > 0
            && shared.size().saturating_mul(100) >= whole.saturating_mul(Self::COVERING_PERCENT)
    }

    /// Its surface, 0 when it is empty.
    fn size(self) -> i64 {
        let side = |from: i32, to: i32| (i64::from(to) - i64::from(from)).max(0);
        side(self.left, self.right).saturating_mul(side(self.top, self.bottom))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn area(left: i32, top: i32, right: i32, bottom: i32) -> Area {
        Area {
            left,
            top,
            right,
            bottom,
        }
    }

    #[test]
    fn a_window_covers_the_screen_it_hides_nearly_whole() {
        let second = area(1920, 0, 3840, 1040);
        // Maximized: its borders go past the screen's edges.
        assert!(area(1912, -8, 3848, 1048).covers(second));
        assert!(area(1920, 0, 3840, 940).covers(second));
        assert!(!area(1920, 0, 3840, 930).covers(second));
        // As large, on the other screen.
        assert!(!area(0, 0, 1920, 1040).covers(second));
        assert!(!second.covers(area(0, 0, 0, 0)));
    }
}
