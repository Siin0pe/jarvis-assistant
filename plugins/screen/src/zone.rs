//! The zone a look asks for: its four arguments, or the whole screen.

use crate::frame::Rect;

/// A zone of one screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Zone {
    /// The whole screen.
    Whole,
    /// A rectangle in pixels from the screen's top-left corner.
    Rect {
        /// Left edge.
        x: i64,
        /// Top edge.
        y: i64,
        /// Width.
        width: u32,
        /// Height.
        height: u32,
    },
}

impl Zone {
    /// Checks the values that do not need the screen's size.
    ///
    /// # Errors
    ///
    /// [`ZoneError::Empty`] for a zero width or height, and
    /// [`ZoneError::NegativeOrigin`] for a start before the screen's corner.
    pub(crate) fn validate(self) -> Result<(), ZoneError> {
        match self {
            Self::Whole => Ok(()),
            Self::Rect {
                x,
                y,
                width,
                height,
            } => {
                if width == 0 || height == 0 {
                    return Err(ZoneError::Empty);
                }
                if x < 0 || y < 0 {
                    return Err(ZoneError::NegativeOrigin { x, y });
                }
                Ok(())
            }
        }
    }

    /// The rectangle this zone is on a screen of `width` by `height` pixels.
    ///
    /// # Errors
    ///
    /// [`ZoneError`] when the zone is empty, starts before the screen, or
    /// leaves it.
    pub(crate) fn rect(self, width: u32, height: u32) -> Result<Rect, ZoneError> {
        self.validate()?;
        match self {
            Self::Whole => Ok(Rect {
                x: 0,
                y: 0,
                width,
                height,
            }),
            Self::Rect {
                x,
                y,
                width: zone_width,
                height: zone_height,
            } => {
                let right = x
                    .checked_add(i64::from(zone_width))
                    .ok_or(ZoneError::Outside {
                        x,
                        y,
                        width: zone_width,
                        height: zone_height,
                        screen_width: width,
                        screen_height: height,
                    })?;
                let bottom = y
                    .checked_add(i64::from(zone_height))
                    .ok_or(ZoneError::Outside {
                        x,
                        y,
                        width: zone_width,
                        height: zone_height,
                        screen_width: width,
                        screen_height: height,
                    })?;
                if right > i64::from(width) || bottom > i64::from(height) {
                    return Err(ZoneError::Outside {
                        x,
                        y,
                        width: zone_width,
                        height: zone_height,
                        screen_width: width,
                        screen_height: height,
                    });
                }
                let x = u32::try_from(x).map_err(|_out_of_range| ZoneError::Outside {
                    x,
                    y,
                    width: zone_width,
                    height: zone_height,
                    screen_width: width,
                    screen_height: height,
                })?;
                let y = u32::try_from(y).map_err(|_out_of_range| ZoneError::Outside {
                    x: i64::from(x),
                    y,
                    width: zone_width,
                    height: zone_height,
                    screen_width: width,
                    screen_height: height,
                })?;
                Ok(Rect {
                    x,
                    y,
                    width: zone_width,
                    height: zone_height,
                })
            }
        }
    }
}

/// Why a zone cannot be used.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(crate) enum ZoneError {
    /// Some of `x`, `y`, `width` and `height` were given, not all four.
    #[error("give x, y, width and height together, or none of them for the whole screen")]
    Incomplete,
    /// A zero width or height.
    #[error("a zone needs a width and a height above zero")]
    Empty,
    /// A start before the screen's top-left corner.
    #[error("the zone starts at ({x}, {y}), before the screen's corner (0, 0)")]
    NegativeOrigin {
        /// Left edge.
        x: i64,
        /// Top edge.
        y: i64,
    },
    /// A zone that leaves the screen.
    #[error(
        "the zone ({x}, {y}) {width}x{height} is outside the {screen_width}x{screen_height} screen"
    )]
    Outside {
        /// Left edge.
        x: i64,
        /// Top edge.
        y: i64,
        /// Width.
        width: u32,
        /// Height.
        height: u32,
        /// The screen's width.
        screen_width: u32,
        /// The screen's height.
        screen_height: u32,
    },
}

#[cfg(test)]
mod tests {
    use super::{Rect, Zone, ZoneError};

    fn target() -> serde_json::Value {
        serde_json::json!({ "kind": "active_window" })
    }

    fn zone(value: &serde_json::Value) -> Result<Zone, String> {
        let mut arguments = value.as_object().expect("an object").clone();
        arguments.insert("target".to_owned(), target());
        crate::look::parse(Some(&arguments))
            .map(|request| request.zone)
            .map_err(|err| err.to_string())
    }

    #[test]
    fn no_zone_is_the_whole_screen() {
        assert_eq!(zone(&serde_json::json!({})).unwrap(), Zone::Whole);
    }

    #[test]
    fn a_zone_is_read_from_its_four_numbers() {
        assert_eq!(
            zone(&serde_json::json!({ "x": 10, "y": 20, "width": 30, "height": 40 })).unwrap(),
            Zone::Rect {
                x: 10,
                y: 20,
                width: 30,
                height: 40,
            }
        );
    }

    #[test]
    fn a_partial_zone_is_refused() {
        let err = zone(&serde_json::json!({ "x": 10 })).unwrap_err();
        assert!(err.contains("together"), "{err}");
    }

    #[test]
    fn an_unknown_field_is_refused() {
        let err = zone(&serde_json::json!({ "zone": "full" })).unwrap_err();
        assert!(err.contains("unknown field"), "{err}");
    }

    #[test]
    fn an_empty_zone_is_refused() {
        let err =
            zone(&serde_json::json!({ "x": 0, "y": 0, "width": 0, "height": 10 })).unwrap_err();
        assert!(err.contains("above zero"), "{err}");
    }

    #[test]
    fn a_zone_before_the_screen_is_refused() {
        let err =
            zone(&serde_json::json!({ "x": -1, "y": 0, "width": 10, "height": 10 })).unwrap_err();
        assert!(err.contains("before the screen's corner"), "{err}");
    }

    #[test]
    fn a_zone_that_leaves_the_screen_is_refused() {
        let zone = Zone::Rect {
            x: 90,
            y: 0,
            width: 20,
            height: 10,
        };
        let err = zone.rect(100, 80).unwrap_err();
        assert!(
            err.to_string().contains("outside the 100x80 screen"),
            "{err}"
        );
        assert_eq!(
            Zone::Rect {
                x: 0,
                y: 70,
                width: 10,
                height: 20,
            }
            .rect(100, 80),
            Err(ZoneError::Outside {
                x: 0,
                y: 70,
                width: 10,
                height: 20,
                screen_width: 100,
                screen_height: 80,
            })
        );
    }

    #[test]
    fn a_zone_inside_the_screen_is_a_rectangle() {
        assert_eq!(
            Zone::Rect {
                x: 10,
                y: 20,
                width: 30,
                height: 40,
            }
            .rect(100, 80),
            Ok(Rect {
                x: 10,
                y: 20,
                width: 30,
                height: 40,
            })
        );
        assert_eq!(
            Zone::Whole.rect(100, 80),
            Ok(Rect {
                x: 0,
                y: 0,
                width: 100,
                height: 80,
            })
        );
    }

    #[test]
    fn a_zone_that_ends_exactly_on_the_right_and_top_edges_is_inside() {
        // The right edge belongs to the screen: `right > width` refuses a
        // zone that ends there, `right >= width` would refuse this one.
        assert_eq!(
            Zone::Rect {
                x: 90,
                y: 0,
                width: 10,
                height: 1,
            }
            .rect(100, 80),
            Ok(Rect {
                x: 90,
                y: 0,
                width: 10,
                height: 1,
            })
        );
        // A full-width zone on the last row touches both remaining edges.
        assert_eq!(
            Zone::Rect {
                x: 0,
                y: 79,
                width: 100,
                height: 1,
            }
            .rect(100, 80),
            Ok(Rect {
                x: 0,
                y: 79,
                width: 100,
                height: 1,
            })
        );
    }
}
