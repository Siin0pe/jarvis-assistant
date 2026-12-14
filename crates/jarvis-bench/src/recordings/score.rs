//! What one replay of a recording tells, and the tallies of a session:
//! wakes on the name, wakes on traps and on the room, word errors in a
//! conversation. Counts only: no transcript leaves this module.

use jarvis_voice::Addressing;
use serde::Serialize;

use super::labels::{Clip, Section};
use crate::metrics::normalize::{Lang, normalize};
use crate::metrics::wer::{WerCounts, word_errors};

/// How long after a name's start its wake may come and still be its own,
/// in seconds: the name, the endpointer's end silence (800 ms), one chunk
/// of Nemotron (1.12 s) and the detector's delays, with a margin.
pub const WAKE_WITHIN_S: f64 = 4.0;

/// What one recording gave.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ClipRun {
    /// When each `voice.wake` came at rest, in seconds of the recording.
    pub wakes: Vec<f64>,
    /// What a conversation heard of it: its `voice.final` texts, in order;
    /// `None` when it was not replayed in a conversation.
    pub conversation: Option<Vec<String>>,
}

/// What the rule makes of a trap's exact words: the recognizer aside.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TrapKind {
    /// No call in the words (« Gervais », « J'ai demandé à Jarvis de… »).
    NotACall,
    /// The words read as a call even written right (« Jarvis, Siri,
    /// Alexa, ils se ressemblent tous un peu. »).
    CallInWords,
}

impl TrapKind {
    fn of(text: &str) -> Self {
        match Addressing::read(text) {
            Addressing::Call { .. } => Self::CallInWords,
            Addressing::Mention | Addressing::Doubt => Self::NotACall,
        }
    }
}

/// Recordings and how many of them did something.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Share {
    /// Recordings.
    pub of: usize,
    /// Those that did it.
    pub did: usize,
}

impl Share {
    fn count(&mut self, did: bool) {
        self.of += 1;
        self.did += usize::from(did);
    }
}

/// A session's tallies.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tally {
    /// Clips of the name alone that woke Jarvis at rest.
    pub name_clips_woken: Share,
    /// Clips of the name alone whose conversation text reads as a call.
    pub name_clips_called: Share,
    /// Names of the series said in a row that woke Jarvis, within
    /// [`WAKE_WITHIN_S`] of their start.
    pub series_names_woken: Share,
    /// Wakes in the series that no name explains.
    pub series_extra_wakes: usize,
    /// Delay from each name's start to its wake, in seconds of audio.
    pub wake_delays_s: Vec<f64>,
    /// Traps with no call in their words that woke Jarvis.
    pub traps_woken: Share,
    /// Traps whose words read as a call, written right.
    pub traps_called_in_words: Share,
    /// Wakes in the room's recordings.
    pub ambient_wakes: usize,
    /// Requests a conversation heard in the room's recordings.
    pub ambient_requests: usize,
    /// Seconds of the room's recordings.
    pub ambient_seconds: f64,
    /// Word errors of the traps' sentences in a conversation.
    pub trap_words: WerCounts,
    /// Recordings the recording page flagged (speech cut, noise).
    pub flagged: usize,
}

impl Tally {
    /// Adds what `run` gave of `clip`, `seconds` long.
    pub fn add(&mut self, clip: &Clip, run: &ClipRun, seconds: f64) {
        self.flagged += usize::from(clip.flagged);
        let text = clip.text.as_deref().unwrap_or_default();
        match clip.section {
            Section::SeriesClip => {
                self.name_clips_woken.count(!run.wakes.is_empty());
                if let Some(heard) = &run.conversation {
                    let called = heard
                        .iter()
                        .any(|said| matches!(Addressing::read(said), Addressing::Call { .. }));
                    self.name_clips_called.count(called);
                }
            }
            Section::Series => self.add_series(&clip.cues, &run.wakes),
            Section::Trap => {
                match TrapKind::of(text) {
                    TrapKind::NotACall => self.traps_woken.count(!run.wakes.is_empty()),
                    TrapKind::CallInWords => self.traps_called_in_words.count(true),
                }
                if let Some(heard) = &run.conversation {
                    self.trap_words += word_errors(
                        &normalize(text, Lang::Fr),
                        &normalize(&heard.join(" "), Lang::Fr),
                    );
                }
            }
            Section::Ambient => {
                self.ambient_wakes += run.wakes.len();
                self.ambient_requests += run.conversation.as_ref().map_or(0, Vec::len);
                self.ambient_seconds += seconds;
            }
        }
    }

    /// Gives each wake to the latest name before it that has none yet,
    /// within [`WAKE_WITHIN_S`]; a wake no name explains is extra.
    fn add_series(&mut self, cues: &[f64], wakes: &[f64]) {
        let mut woken = vec![false; cues.len()];
        for &wake in wakes {
            let name =
                cues.iter().enumerate().rev().find(|&(index, &cue)| {
                    cue <= wake && wake - cue <= WAKE_WITHIN_S && !woken[index]
                });
            match name {
                Some((index, &cue)) => {
                    woken[index] = true;
                    self.wake_delays_s.push(wake - cue);
                }
                None => self.series_extra_wakes += 1,
            }
        }
        for did in woken {
            self.series_names_woken.count(did);
        }
    }

    /// Both sessions' tallies together.
    pub fn merge(&mut self, other: &Self) {
        let add = |a: &mut Share, b: Share| {
            a.of += b.of;
            a.did += b.did;
        };
        add(&mut self.name_clips_woken, other.name_clips_woken);
        add(&mut self.name_clips_called, other.name_clips_called);
        add(&mut self.series_names_woken, other.series_names_woken);
        self.series_extra_wakes += other.series_extra_wakes;
        self.wake_delays_s.extend_from_slice(&other.wake_delays_s);
        add(&mut self.traps_woken, other.traps_woken);
        add(&mut self.traps_called_in_words, other.traps_called_in_words);
        self.ambient_wakes += other.ambient_wakes;
        self.ambient_requests += other.ambient_requests;
        self.ambient_seconds += other.ambient_seconds;
        self.trap_words += other.trap_words;
        self.flagged += other.flagged;
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{ClipRun, Share, Tally};
    use crate::recordings::labels::{Clip, Section};

    fn clip(section: Section, text: Option<&str>, cues: &[f64]) -> Clip {
        Clip {
            path: PathBuf::from("a.wav"),
            section,
            text: text.map(str::to_owned),
            cues: cues.to_vec(),
            flagged: false,
        }
    }

    fn run(wakes: &[f64], conversation: Option<&[&str]>) -> ClipRun {
        ClipRun {
            wakes: wakes.to_vec(),
            conversation: conversation.map(|texts| texts.iter().map(|&t| t.to_owned()).collect()),
        }
    }

    #[test]
    fn a_wake_counts_for_the_latest_name_before_it_and_once() {
        let mut tally = Tally::default();
        let series = clip(Section::Series, Some("Jarvis"), &[1.0, 3.5, 6.0, 8.5]);
        // The first name woken twice, the third never, a wake long after
        // the last.
        tally.add(&series, &run(&[2.5, 2.9, 5.0, 9.9, 20.0], None), 22.0);
        assert_eq!(tally.series_names_woken, Share { of: 4, did: 3 });
        assert_eq!(tally.series_extra_wakes, 2);
        assert_eq!(tally.wake_delays_s.len(), 3);
    }

    #[test]
    fn a_trap_that_reads_as_a_call_is_kept_apart_from_the_recognizer() {
        let mut tally = Tally::default();
        let mention = clip(
            Section::Trap,
            Some("Mon collègue a installé Jarvis hier soir."),
            &[],
        );
        let call = clip(
            Section::Trap,
            Some("Jarvis, Siri, Alexa, ils se ressemblent tous un peu."),
            &[],
        );
        tally.add(
            &mention,
            &run(&[1.0], Some(&["mon collègue a installé jarvis hier soir"])),
            3.0,
        );
        tally.add(&call, &run(&[1.0], None), 3.0);
        assert_eq!(tally.traps_woken, Share { of: 1, did: 1 });
        assert_eq!(tally.traps_called_in_words, Share { of: 1, did: 1 });
        assert_eq!(tally.trap_words.errors(), 0);
        assert_eq!(tally.trap_words.reference_words, 7);
    }

    #[test]
    fn a_name_clip_counts_its_wake_and_its_call_in_a_conversation() {
        let mut tally = Tally::default();
        let name = clip(Section::SeriesClip, Some("Jarvis"), &[]);
        tally.add(&name, &run(&[0.9], Some(&["Jarvis."])), 2.0);
        tally.add(&name, &run(&[], Some(&["J'arrive."])), 2.0);
        assert_eq!(tally.name_clips_woken, Share { of: 2, did: 1 });
        assert_eq!(tally.name_clips_called, Share { of: 2, did: 1 });
    }

    #[test]
    fn the_room_counts_its_wakes_and_requests_over_its_length() {
        let mut tally = Tally::default();
        let room = clip(Section::Ambient, None, &[]);
        tally.add(&room, &run(&[10.0], Some(&["bruit", "autre"])), 300.0);
        let mut both = tally.clone();
        both.merge(&tally);
        assert_eq!((both.ambient_wakes, both.ambient_requests), (2, 4));
        assert!((both.ambient_seconds - 600.0).abs() < 1e-9);
    }
}
