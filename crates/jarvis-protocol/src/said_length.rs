//! A length of time as a user says it: « dans dix minutes », « une petite
//! heure et demie », « 1,5 heure », "half an hour".
//!
//! The core compares the lengths of a request with the ones a model wrote,
//! and the reminders count them from now (JAR-526): one reader for both, so a
//! phrase is never a length for one and nothing for the other.
//!
//! No crate reads French lengths whole: `duckling` 0.4 gives five hours for
//! « 1,5 heure » and one for « une heure et demie ». `text2num` reads the
//! numbers, `strsim` the typing mistakes.
//!
//! A length is read only when each word around it is known to leave it as it
//! is, up to what it is for (« pour les pâtes », « au four »). An unknown word
//! there, or one that changes it (« ou », « moins », another number), makes it
//! unread, and [`is_unread`] says so: one question too many is better than a
//! wrong timer.

mod answer;
mod change;
mod context;
mod neutral;
mod numbers;
mod read;
mod replace;
mod resize;
mod scan;
mod shift;
mod sum;
mod unit;
mod vocabulary;
mod words;

pub use answer::{
    answered_length, corrected_length, lacks_a_length, mentions, mentions_none, names_one,
    says_only_a_length, takes_time_off,
};
pub use change::{Change, change, is_tied};
pub use read::{SaidLength, is_bare_number, names_a_timer, read, says_from_now};
pub use replace::{is_the_new_length, new_length};
pub use scan::{gives, is_unread, lasts_as_long};
pub use shift::{Shift, in_words, shift, whole_length};
pub use unit::Unit;
pub use vocabulary::{DAY_PARTS, FROM_NOW, TIMERS};

#[cfg(test)]
mod tests;
