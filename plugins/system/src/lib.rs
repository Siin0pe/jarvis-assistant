//! `jarvis.system`: a closed list of typed commands on the computer. It
//! reads the time, the disks, the processor, memory and battery, the open
//! programs and windows, and the volume; it works out a calculation, a
//! duration or a date, opens an application among those the system's menu shows or a folder
//! the gate checked, sets the volume, and places, minimises or asks to close
//! an open window. No argument is ever run as a command.
//!
//! ```
//! assert_eq!(jarvis_system::PROGRAMS_MAX, 30);
//! ```

mod calculate;
mod clock;
mod dates;
mod duration;
mod error;
mod launch;
mod names;
mod readings;
mod server;
mod taskbar;
mod volume;
mod window_actions;

pub use calculate::calculate;
pub use clock::time;
pub use dates::dates;
pub use duration::{Asked, duration, when};
pub use error::SystemError;
pub use launch::{open_app, open_folder};
pub use readings::{PROGRAMS_MAX, Programs, disks, machine, programs};
pub use server::SystemServer;
pub use volume::{read_volume, set_volume};
pub use window_actions::{WindowPlace, close_window, minimize_all, place_window};
