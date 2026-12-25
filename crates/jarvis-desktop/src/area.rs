//! Areas of the desktop: how much of a screen a window hides, the halves of a
//! screen, and moving a window to the next screen.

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

    /// Its width, 0 when empty.
    pub(crate) fn width(self) -> i32 {
        i32::try_from(span(self.left, self.right)).unwrap_or(i32::MAX)
    }

    /// Its height, 0 when empty.
    pub(crate) fn height(self) -> i32 {
        i32::try_from(span(self.top, self.bottom)).unwrap_or(i32::MAX)
    }

    /// The left half of this screen's working area.
    pub(crate) fn left_half(self) -> Self {
        Self {
            left: self.left,
            top: self.top,
            right: self.midpoint_x(),
            bottom: self.bottom,
        }
    }

    /// The right half of this screen's working area.
    pub(crate) fn right_half(self) -> Self {
        Self {
            left: self.midpoint_x(),
            top: self.top,
            right: self.right,
            bottom: self.bottom,
        }
    }

    /// This window moved from screen `from` to screen `to`: same relative
    /// place within `to`, with its size bounded to `to`'s working area.
    pub(crate) fn moved_to(self, from: Self, to: Self) -> Self {
        let (left, right) = move_axis(
            self.left,
            self.right,
            from.left,
            from.right,
            to.left,
            to.right,
        );
        let (top, bottom) = move_axis(
            self.top,
            self.bottom,
            from.top,
            from.bottom,
            to.top,
            to.bottom,
        );
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    /// The horizontal midpoint, safe with negative coordinates.
    fn midpoint_x(self) -> i32 {
        let mid = i64::from(self.left) + span(self.left, self.right) / 2;
        i32::try_from(mid).unwrap_or(self.left)
    }

    /// Its surface, 0 when it is empty.
    fn size(self) -> i64 {
        span(self.left, self.right).saturating_mul(span(self.top, self.bottom))
    }
}

/// The next screen after `current` in `screens`, wrapping around. `None` when
/// there is only one screen or `current` is not among them.
pub(crate) fn next_screen(screens: &[(usize, Area)], current: usize) -> Option<Area> {
    if screens.len() < 2 {
        return None;
    }
    let position = screens.iter().position(|&(id, _)| id == current)?;
    Some(screens[(position + 1) % screens.len()].1)
}

/// Non-negative distance from `start` to `end`.
fn span(start: i32, end: i32) -> i64 {
    (i64::from(end) - i64::from(start)).max(0)
}

/// Moves `[start, end]` from `[from_start, from_end]` into `[to_start, to_end]`,
/// keeping its relative offset and clamping its length to the target span.
fn move_axis(
    start: i32,
    end: i32,
    from_start: i32,
    from_end: i32,
    to_start: i32,
    to_end: i32,
) -> (i32, i32) {
    let from_span = span(from_start, from_end);
    let to_span = span(to_start, to_end);
    let length = span(start, end).min(to_span);
    let offset = if from_span > 0 {
        let rel = i64::from(start) - i64::from(from_start);
        rel.saturating_mul(to_span) / from_span
    } else {
        0
    };
    let placed = i64::from(to_start) + offset.clamp(0, to_span - length);
    let new_start = i32::try_from(placed).unwrap_or(to_start);
    let new_end = i32::try_from(placed + length).unwrap_or(to_end);
    (new_start, new_end)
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

    #[test]
    fn screen_halves_split_even_and_negative_monitors_without_a_gap() {
        let primary = area(0, 0, 1920, 1040);
        assert_eq!(primary.left_half(), area(0, 0, 960, 1040));
        assert_eq!(primary.right_half(), area(960, 0, 1920, 1040));
        assert_eq!(primary.left_half().width(), 960);
        assert_eq!(primary.left_half().height(), 1040);

        // A screen placed to the left of the primary one has negative x.
        let left_screen = area(-1920, 40, 0, 1080);
        assert_eq!(left_screen.left_half(), area(-1920, 40, -960, 1080));
        assert_eq!(left_screen.right_half(), area(-960, 40, 0, 1080));

        // An odd width leaves no gap and no overlap between the two halves.
        let odd = area(-1367, 0, 0, 728);
        assert_eq!(odd.left_half(), area(-1367, 0, -684, 728));
        assert_eq!(odd.right_half(), area(-684, 0, 0, 728));
        assert_eq!(odd.left_half().right, odd.right_half().left);
    }

    #[test]
    fn next_screen_cycles_and_refuses_a_single_screen() {
        let a = area(0, 0, 1920, 1040);
        let b = area(1920, 0, 3840, 1040);
        let c = area(-1920, 0, 0, 1040);
        assert_eq!(next_screen(&[], 1), None);
        assert_eq!(next_screen(&[(1, a)], 1), None);
        assert_eq!(next_screen(&[(1, a), (2, b)], 1), Some(b));
        assert_eq!(next_screen(&[(1, a), (2, b)], 2), Some(a));
        assert_eq!(next_screen(&[(1, a), (2, b), (3, c)], 2), Some(c));
        assert_eq!(next_screen(&[(1, a), (2, b), (3, c)], 3), Some(a));
        assert_eq!(next_screen(&[(1, a), (2, b)], 99), None);
    }

    #[test]
    fn moving_to_another_screen_keeps_relative_place_and_bounds_size() {
        let primary = area(0, 0, 1920, 1040);
        let left = area(-1920, 0, 0, 1040);
        let small = area(1920, 0, 3200, 720);
        let wide = area(1920, 0, 4480, 1400);

        // Same size, negative coordinates: identical offset and size.
        let window = area(200, 100, 1000, 700);
        assert_eq!(window.moved_to(primary, left), area(-1720, 100, -920, 700));

        // Window larger than the destination working area is bounded to it.
        let large = area(100, 50, 1700, 950);
        assert_eq!(large.moved_to(primary, small), small);

        // Right half on 1920 moves to start at the midpoint of 2560, keeping size.
        let right_half = area(960, 0, 1920, 1040);
        assert_eq!(right_half.moved_to(primary, wide), area(3200, 0, 4160, 1040));

        // A window slightly past the left edge is clamped inside the destination.
        let past_edge = area(-8, 0, 792, 600);
        assert_eq!(past_edge.moved_to(primary, small), area(1920, 0, 2720, 600));
    }
}
