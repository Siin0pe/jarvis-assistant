//! French stop phrases, French then the « stop » forms that end a request.

use super::phrase::{ARRETE, OverVoice, STOP};

pub(super) const PHRASES: &[(&str, OverVoice)] = &[
    (STOP, OverVoice::Cuts),
    // The imperative of « stopper » too.
    ("stoppe", OverVoice::Cuts),
    ("stopp", OverVoice::Cuts),
    ("stop toi", OverVoice::NoCut),
    ("stoppe-toi", OverVoice::NoCut),
    ("tais-toi", OverVoice::CutsUnsaid),
    ("taisez-vous", OverVoice::NoCut),
    ("chut", OverVoice::CutsUnsaid),
    ("attends", OverVoice::CutsUnsaid),
    // The imperative only: Jarvis says « arrêt » too.
    (ARRETE, OverVoice::CutsReadWhole),
    ("arrête-toi", OverVoice::NoCut),
    ("arrêtes", OverVoice::NoCut),
    ("arrêtes-toi", OverVoice::NoCut),
    ("arrêtez", OverVoice::NoCut),
    ("arrêtez-vous", OverVoice::NoCut),
    ("silence", OverVoice::NoCut),
    ("ça suffit", OverVoice::NoCut),
];
