//! English words the follow-up rule reads, folded as the direct commands
//! fold them: lower case, without accents, apostrophes written `'`.

/// Sounds a recognizer writes for a hesitation, a breath or a noise of the
/// room: never a request on their own.
pub(super) const SOUNDS: &[&str] = &["uh", "um", "huh", "mm"];

/// Words of five letters or more that any talk holds, whatever its subject:
/// two sentences that share only these share no subject.
pub(super) const COMMON: &[&str] = &[
    "about", "after", "again", "because", "before", "being", "could", "every", "going", "hello",
    "never", "other", "people", "really", "right", "should", "still", "thanks", "their", "there",
    "these", "thing", "things", "think", "those", "today", "where", "which", "would",
];
