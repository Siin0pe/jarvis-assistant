//! What one replay of a recording tells, and the tallies of a session:
//! wakes on the name, wakes on traps and on the room, word errors in a
//! conversation, stops missed and wrong. Counts only: no transcript leaves this module.

use jarvis_protocol::VoiceEvent;
use jarvis_voice::{Addressing, opens_on_stop};
use serde::Serialize;

use super::labels::{Clip, Section};
use super::over_voice::OverVoice;
use crate::metrics::normalize::{Lang, normalize};
use crate::metrics::wer::{WerCounts, word_errors};

/// How long after a name's start its wake may come and still be its own,
/// in seconds: the name, the endpointer's end silence (800 ms, the text of
/// a call ending on the name), one chunk of Nemotron (1.12 s) and the
/// detector's delays, with a margin.
pub const WAKE_WITHIN_S: f64 = 4.0;

/// What one recording gave.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ClipRun {
    /// When each `voice.wake` came at rest, in seconds of the recording.
    pub wakes: Vec<f64>,
    /// Whether a conversation heard a stop in it.
    pub stop: bool,
    /// What a conversation heard of it: its `voice.final` texts, in order;
    /// `None` when it was not replayed in a conversation.
    pub conversation: Option<Vec<String>>,
    /// In the conversation, the speech starts before each transcript.
    pub starts_per_final: Vec<usize>,
    /// What a conversation opened at its middle heard; `None` when it was
    /// not replayed so.
    pub opened: Option<Opened>,
    /// What the sentence said over Jarvis's voice gave; `None` when it was
    /// not replayed so.
    pub over: Option<OverVoice>,
}

/// Characters past which the core reads a transcript as a flow of speech,
/// not a reply (`FLOW_CHARS` of its follow-up rule).
pub const FLOW_CHARS: usize = 200;

/// Words a transcript may hold beyond its sentence before it counts as
/// holding Jarvis's: a recognizer's own errors add one or two.
pub const EXTRA_WORDS: usize = 2;

/// A recording replayed at rest up to its middle, then in a conversation:
/// the shortcut pressed while the user speaks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Opened {
    /// A speech start was told when the conversation opened, or after.
    pub started: bool,
    /// A transcript came once it opened.
    pub heard: bool,
}

impl Opened {
    /// What `events` tell, the conversation opened at `middle_s`.
    #[must_use]
    pub fn of(events: &[(f64, VoiceEvent)], middle_s: f64) -> Self {
        let after = || events.iter().filter(move |(at, _)| *at >= middle_s);
        Self {
            started: after().any(|(_, event)| *event == VoiceEvent::SpeechStart),
            heard: after().any(|(_, event)| matches!(event, VoiceEvent::Final { .. })),
        }
    }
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
            Addressing::NotACall => Self::NotACall,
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
    /// Traps' transcripts in a conversation whose speech started more than
    /// once before them.
    pub trap_starts_again: Share,
    /// Traps replayed with a conversation opened at their middle that told
    /// a speech start then.
    pub opened_started: Share,
    /// Traps replayed with a conversation opened at their middle that gave
    /// a transcript.
    pub opened_heard: Share,
    /// Traps said over Jarvis's voice that cut him.
    pub over_barged: Share,
    /// Traps said over Jarvis's voice that gave a transcript.
    pub over_heard: Share,
    /// Their transcripts past [`FLOW_CHARS`]: dropped as a flow of speech.
    pub over_flow: Share,
    /// Their transcripts holding more than [`EXTRA_WORDS`] words beyond the
    /// sentence: Jarvis's echo kept with the user's words.
    pub over_extra_words: Share,
    /// Traps said over Jarvis's voice whose sentence opens on a stop, where
    /// he was not cut.
    pub over_stops_missed: Share,
    /// Room recordings replayed over Jarvis's voice where he was cut.
    pub over_stops_wrong: Share,
    /// Recordings whose sentence opens on a stop, where none was heard.
    pub stops_missed: Share,
    /// The other recordings, where a stop was heard.
    pub stops_wrong: Share,
    /// Recordings the recording page flagged (speech cut, noise).
    pub flagged: usize,
}

impl Tally {
    /// Adds what `run` gave of `clip`, `seconds` long.
    pub fn add(&mut self, clip: &Clip, run: &ClipRun, seconds: f64) {
        self.flagged += usize::from(clip.flagged);
        let text = clip.text.as_deref().unwrap_or_default();
        if opens_on_stop(text) {
            self.stops_missed.count(!run.stop);
        } else {
            self.stops_wrong.count(run.stop);
        }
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
                for &starts in &run.starts_per_final {
                    self.trap_starts_again.count(starts > 1);
                }
                if let Some(opened) = run.opened {
                    self.opened_started.count(opened.started);
                    self.opened_heard.count(opened.heard);
                }
                if let Some(over) = &run.over {
                    self.add_over(text, over);
                }
            }
            Section::Ambient => {
                self.ambient_wakes += run.wakes.len();
                self.ambient_requests += run.conversation.as_ref().map_or(0, Vec::len);
                self.ambient_seconds += seconds;
                if let Some(over) = &run.over {
                    self.over_stops_wrong.count(over.barged);
                }
            }
        }
    }

    /// What a trap's sentence `text` said over Jarvis gave.
    fn add_over(&mut self, text: &str, over: &OverVoice) {
        self.over_barged.count(over.barged);
        self.over_heard.count(!over.heard.is_empty());
        if opens_on_stop(text) {
            self.over_stops_missed.count(!over.barged);
        }
        let words = normalize(text, Lang::Fr).len();
        for heard in &over.heard {
            self.over_flow.count(heard.chars().count() > FLOW_CHARS);
            let heard_words = normalize(heard, Lang::Fr).len();
            self.over_extra_words
                .count(heard_words > words + EXTRA_WORDS);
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
        add(&mut self.trap_starts_again, other.trap_starts_again);
        add(&mut self.opened_started, other.opened_started);
        add(&mut self.opened_heard, other.opened_heard);
        add(&mut self.over_barged, other.over_barged);
        add(&mut self.over_heard, other.over_heard);
        add(&mut self.over_flow, other.over_flow);
        add(&mut self.over_extra_words, other.over_extra_words);
        add(&mut self.over_stops_missed, other.over_stops_missed);
        add(&mut self.over_stops_wrong, other.over_stops_wrong);
        add(&mut self.stops_missed, other.stops_missed);
        add(&mut self.stops_wrong, other.stops_wrong);
        self.flagged += other.flagged;
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use jarvis_protocol::{Lang, VoiceEvent};

    use super::{ClipRun, Opened, OverVoice, Share, Tally};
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
            stop: false,
            conversation: conversation.map(|texts| texts.iter().map(|&t| t.to_owned()).collect()),
            starts_per_final: Vec::new(),
            opened: None,
            over: None,
        }
    }

    #[test]
    fn a_trap_said_over_jarvis_counts_its_cut_its_flows_and_his_words_kept() {
        let mut tally = Tally::default();
        let trap = clip(Section::Trap, Some("Il fait beau ce matin."), &[]);
        let long = "il fait beau ce matin ".repeat(10);
        let replay = ClipRun {
            over: Some(OverVoice {
                barged: true,
                heard: vec![
                    "demain il pleuvra il fait beau ce matin".to_owned(),
                    long,
                    "il fait beau ce matin".to_owned(),
                ],
            }),
            ..run(&[], None)
        };
        tally.add(&trap, &replay, 3.0);
        assert_eq!(tally.over_barged, Share { of: 1, did: 1 });
        assert_eq!(tally.over_heard, Share { of: 1, did: 1 });
        assert_eq!(tally.over_flow, Share { of: 3, did: 1 });
        assert_eq!(tally.over_extra_words, Share { of: 3, did: 2 });
    }

    #[test]
    fn a_trap_counts_its_restarts_and_a_conversation_opened_at_its_middle() {
        let mut tally = Tally::default();
        let trap = clip(Section::Trap, Some("Il fait beau."), &[]);
        let heard = VoiceEvent::Final {
            text: "il fait beau".to_owned(),
            lang: Lang::Fr,
            speech_start_ms: Some(jarvis_protocol::Timestamp::new(0)),
            speech_end_ms: jarvis_protocol::Timestamp::new(0),
        };
        let opened = Opened::of(
            &[
                (0.5, VoiceEvent::SpeechStart),
                (1.6, VoiceEvent::SpeechStart),
                (2.5, heard),
            ],
            1.5,
        );
        assert_eq!(
            opened,
            Opened {
                started: true,
                heard: true
            }
        );
        let replay = ClipRun {
            starts_per_final: vec![2, 1],
            opened: Some(opened),
            ..run(&[], Some(&["il fait beau"]))
        };
        tally.add(&trap, &replay, 3.0);
        assert_eq!(tally.trap_starts_again, Share { of: 2, did: 1 });
        assert_eq!(tally.opened_started, Share { of: 1, did: 1 });
        assert_eq!(tally.opened_heard, Share { of: 1, did: 1 });
        assert_eq!(
            Opened::of(&[(0.5, VoiceEvent::SpeechStart)], 1.5),
            Opened::default()
        );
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
    fn a_stop_is_missed_on_a_sentence_that_opens_on_one_and_wrong_on_another() {
        let mut tally = Tally::default();
        let stop = clip(Section::Trap, Some("Arrête le minuteur."), &[]);
        let other = clip(Section::Trap, Some("Il faut que ça stop."), &[]);
        let room = clip(Section::Ambient, None, &[]);
        let heard = |stop| ClipRun {
            stop,
            ..run(&[], None)
        };
        tally.add(&stop, &heard(true), 2.0);
        tally.add(&stop, &heard(false), 2.0);
        tally.add(&other, &heard(true), 2.0);
        tally.add(&other, &heard(false), 2.0);
        tally.add(&room, &heard(false), 2.0);
        assert_eq!(tally.stops_missed, Share { of: 2, did: 1 });
        assert_eq!(tally.stops_wrong, Share { of: 3, did: 1 });
    }

    #[test]
    fn over_voice_stops_are_missed_on_stop_traps_and_wrong_on_the_room_only() {
        let mut tally = Tally::default();
        let stop = clip(Section::Trap, Some("Attends."), &[]);
        let speech = clip(Section::Trap, Some("Il fait beau."), &[]);
        let room = clip(Section::Ambient, None, &[]);
        let over = |barged| ClipRun {
            over: Some(OverVoice {
                barged,
                heard: Vec::new(),
            }),
            ..run(&[], None)
        };
        tally.add(&stop, &over(true), 2.0);
        tally.add(&stop, &over(false), 2.0);
        // A trap where the user speaks is never a wrong stop over the voice.
        tally.add(&speech, &over(true), 2.0);
        tally.add(&room, &over(true), 2.0);
        tally.add(&room, &over(false), 2.0);
        assert_eq!(tally.over_stops_missed, Share { of: 2, did: 1 });
        assert_eq!(tally.over_stops_wrong, Share { of: 2, did: 1 });
        let mut both = tally.clone();
        both.merge(&tally);
        assert_eq!(both.over_stops_missed, Share { of: 4, did: 2 });
        assert_eq!(both.over_stops_wrong, Share { of: 4, did: 2 });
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
