//! The volume of the default output: a leaf the volume module and each
//! system's module import.

/// The default output's volume.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Volume {
    /// The level, in percent.
    pub(super) level: u32,
    /// Whether the output is muted.
    pub(super) muted: bool,
}

impl Volume {
    /// The volume as the model reads it.
    pub(super) fn said(self) -> String {
        let level = self.level;
        if self.muted {
            format!("The volume is {level} %, muted.")
        } else {
            format!("The volume is {level} %.")
        }
    }
}
