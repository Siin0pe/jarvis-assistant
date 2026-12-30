//! French words the follow-up rule reads, folded as the direct commands
//! fold them: lower case, without accents, apostrophes written `'`.

/// Sounds a recognizer writes for a hesitation, a breath or a noise of the
/// room: never a request on their own.
pub(super) const SOUNDS: &[&str] = &[
    "euh", "heu", "hum", "hmm", "mmh", "mh", "hm", "ah", "oh", "eh", "hein", "bah", "ben", "pff",
];
