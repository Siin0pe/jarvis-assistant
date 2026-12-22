//! `jarvis.system`: a closed list of typed commands on the computer. It
//! reads the time, the disks, the processor, memory and battery, the open
//! programs and the volume; it opens an application among the Start menu's
//! shortcuts or a folder the gate checked, and sets the volume. No argument
//! is ever run as a command.
//!
//! ```
//! assert_eq!(jarvis_system::PROGRAMS_MAX, 30);
//! ```

mod apps;
mod battery;
mod clock;
mod error;
mod launch;
mod power;
mod readings;
mod server;
mod volume;

pub use apps::{APPS_MAX, App};
pub use clock::time;
pub use error::SystemError;
pub use launch::{open_app, open_folder};
pub use readings::{PROGRAMS_MAX, disks, machine, programs};
pub use server::SystemServer;
pub use volume::{read_volume, set_volume};
