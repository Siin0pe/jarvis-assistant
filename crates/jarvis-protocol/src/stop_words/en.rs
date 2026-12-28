//! English stop phrases.

use super::phrase::OverVoice;

pub(super) const PHRASES: &[(&str, OverVoice)] = &[
    ("wait", OverVoice::NoCut),
    ("stop it", OverVoice::NoCut),
    ("stop talking", OverVoice::NoCut),
    ("shut up", OverVoice::NoCut),
    ("be quiet", OverVoice::NoCut),
    ("quiet", OverVoice::NoCut),
    ("hush", OverVoice::NoCut),
    ("shush", OverVoice::NoCut),
    ("enough", OverVoice::NoCut),
    ("that's enough", OverVoice::NoCut),
];
