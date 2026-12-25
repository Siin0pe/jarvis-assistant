//! An orchestrator over the real agent loop, with the protocol's mock
//! voice and scripted model, and helpers to read its events. Shared by the
//! orchestrator's test files through `#[path]`, next to `fakes.rs`.
//!
//! The files: [`clock`] the tests' time, [`setup`] the orchestrator and its
//! ports, [`events`] what a test sends and reads, [`driven`] an engine the
//! test drives, and [`profiles`] the profiles a switch sees.
//!
//! Each file is named by `#[path]`, as [`cards`] is. They are re-exported
//! whole: a test file uses only a part of the support.

#![allow(
    dead_code,
    reason = "each test file uses a different part of the support"
)]
#![expect(
    unused_imports,
    reason = "a test file uses only the re-exports it needs"
)]

#[path = "cards.rs"]
mod cards;
#[path = "clock.rs"]
mod clock;
#[path = "driven.rs"]
mod driven;
#[path = "events.rs"]
mod events;
#[path = "profiles.rs"]
mod profiles;
#[path = "setup.rs"]
mod setup;

pub(crate) use cards::FakeCards;
pub(crate) use clock::{FixedClock, ManualClock, NOW_MS};
pub(crate) use driven::{DrivenEngine, done};
pub(crate) use events::{
    ask, eventually, kind, next, said, spoken_turn, until, until_ended, wake, woke,
};
pub(crate) use profiles::FakeProfiles;
pub(crate) use setup::{
    Setup, config, setup, setup_config, setup_engine, setup_engine_clocked, setup_engine_on,
    setup_engine_recording, setup_engine_with_cards, setup_engine_with_voice, setup_with,
};
