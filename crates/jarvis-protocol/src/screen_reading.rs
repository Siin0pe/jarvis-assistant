//! How finely the model reads a screen capture (« Lecture de l'écran »):
//! the visual tokens llama-server gives one image (`--image-max-tokens`),
//! and where the vision projector runs, which sets the default (ADR-0088).

use jarvis_protocol_derive::WireName;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Where the vision projector runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectorPlace {
    /// On the processor (`--no-mmproj-offload`): the language model keeps
    /// the graphics card's memory.
    Processor,
    /// On the graphics card, beside the language model.
    Gpu,
}

/// Where every launch of llama-server puts the vision projector: on the
/// graphics card, beside compute, while excess weights offload to RAM
/// automatically (ADR-0117, superseding ADR-0088 decision 1).
pub const PROJECTOR_PLACE: ProjectorPlace = ProjectorPlace::Gpu;

/// How finely the model reads a screen capture (« Lecture de l'écran »):
/// fast, or precise enough for small figures. Times measured on the 8 GB
/// profile with the projector on the processor (ADR-0088).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS, WireName)]
#[serde(rename_all = "camelCase")]
#[wire_name(all = "ALL")]
#[ts(export)]
pub enum ScreenReading {
    /// 512 visual tokens per image: about 8 s per screen; titles and lines
    /// of code are read, a small figure may slip.
    Fast,
    /// 1,280 visual tokens per image: about 27 s per screen; small figures
    /// are read.
    Precise,
}

impl ScreenReading {
    /// The reading a projector at `place` gives by default: fast on the
    /// processor, where a precise read takes about 27 s; precise on the
    /// graphics card, where it takes about 2 s.
    #[must_use]
    pub const fn for_projector(place: ProjectorPlace) -> Self {
        match place {
            ProjectorPlace::Processor => Self::Fast,
            ProjectorPlace::Gpu => Self::Precise,
        }
    }

    /// The most visual tokens llama-server gives one image
    /// (`--image-max-tokens`); it shrinks a larger image. 512 is the least
    /// that keeps a title and a line of code legible; 1,280 is the most the
    /// screen plugin sends for one look.
    #[must_use]
    pub const fn image_max_tokens(self) -> u32 {
        match self {
            Self::Fast => 512,
            Self::Precise => 1_280,
        }
    }
}

impl Default for ScreenReading {
    /// The reading of the projector's place in every launch.
    fn default() -> Self {
        Self::for_projector(PROJECTOR_PLACE)
    }
}

#[cfg(test)]
mod tests {
    use super::{PROJECTOR_PLACE, ProjectorPlace, ScreenReading};

    #[test]
    fn the_projector_on_the_graphics_card_reads_precisely_by_default() {
        assert_eq!(PROJECTOR_PLACE, ProjectorPlace::Gpu);
        assert_eq!(ScreenReading::default(), ScreenReading::Precise);
    }

    #[test]
    fn the_projector_on_the_processor_reads_fast() {
        assert_eq!(
            ScreenReading::for_projector(ProjectorPlace::Processor),
            ScreenReading::Fast
        );
    }

    #[test]
    fn each_reading_bounds_an_image_by_its_measured_tokens() {
        assert_eq!(ScreenReading::Fast.image_max_tokens(), 512);
        assert_eq!(ScreenReading::Precise.image_max_tokens(), 1_280);
    }
}
