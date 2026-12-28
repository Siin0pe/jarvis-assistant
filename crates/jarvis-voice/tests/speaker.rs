//! The sentence queue with a fake engine and a fake audio output: order of
//! the sentences, playback without a gap, and the voice events.

#[path = "support/tts.rs"]
mod tts;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use jarvis_protocol::{Lang, VoiceEvent};
use tts::{
    Entry, FIRST, PATIENCE, SECOND, STOP_BUDGET, ended, heard, played, silent, speaker,
    speaker_with, started, synthesized, turn, wait_for,
};

fn syntheses(entries: &[Entry]) -> Vec<Entry> {
    entries
        .iter()
        .filter(|entry| matches!(entry, Entry::Synthesized(_)))
        .cloned()
        .collect()
}

/// The `tts.sentence` event of a turn's sentence.
fn sentence(id: &str, index: u32) -> Entry {
    Entry::Event(VoiceEvent::TtsSentence {
        turn_id: turn(id),
        index,
    })
}

/// The sentences' events of the log, in order.
fn sentences(entries: &[Entry]) -> Vec<Entry> {
    entries
        .iter()
        .filter(|entry| matches!(entry, Entry::Event(VoiceEvent::TtsSentence { .. })))
        .cloned()
        .collect()
}

#[test]
fn plays_the_whole_answer_in_order_between_its_events() {
    let (speaker, log, woken) = speaker();
    for text in [FIRST, SECOND, "Et la fin."] {
        speaker.speak(text.to_owned(), turn("a"), Lang::Fr).unwrap();
    }
    speaker.end_turn(turn("a")).unwrap();
    let entries = wait_for(&log, &woken, &ended("a"));
    assert_eq!(
        heard(&entries),
        [
            started("a"),
            played(FIRST),
            played(SECOND),
            played("Et la fin."),
            ended("a"),
        ]
    );
}

#[test]
fn starts_at_the_first_sound_without_waiting_for_the_rest_of_the_answer() {
    let (speaker, log, woken) = speaker();
    speaker
        .speak(FIRST.to_owned(), turn("a"), Lang::Fr)
        .unwrap();
    // The answer goes on: no other sentence and no end of turn yet.
    let entries = wait_for(&log, &woken, &played(FIRST));
    assert_eq!(
        entries,
        [
            synthesized(FIRST),
            started("a"),
            sentence("a", 0),
            played(FIRST)
        ],
        "tts.started and tts.sentence just before the first sound"
    );
    std::thread::sleep(Duration::from_millis(200));
    assert!(
        !log.entries().contains(&ended("a")),
        "the turn has not ended: {:?}",
        log.entries()
    );
    speaker
        .speak(SECOND.to_owned(), turn("a"), Lang::Fr)
        .unwrap();
    speaker.end_turn(turn("a")).unwrap();
    let entries = wait_for(&log, &woken, &ended("a"));
    assert_eq!(
        heard(&entries),
        [started("a"), played(FIRST), played(SECOND), ended("a")],
        "one tts.started per turn"
    );
}

/// The next sentence is synthesized while the previous one plays, so it is
/// ready when that one ends. The output holds the first sentence until the
/// second is synthesized: a queue that synthesized only between sentences
/// would never get there.
#[test]
fn synthesizes_the_next_sentence_while_one_plays() {
    let (synthesized_tx, synthesized_rx) = mpsc::channel::<String>();
    let overlapped = Arc::new(AtomicBool::new(false));
    let seen = Arc::clone(&overlapped);
    let (speaker, log, woken) = speaker_with(
        Box::new(move |text| {
            if synthesized_tx.send(text.to_owned()).is_err() {
                // The output stopped waiting.
            }
        }),
        Box::new(move |text| {
            if text == FIRST {
                let second = loop {
                    match synthesized_rx.recv_timeout(PATIENCE) {
                        Ok(synthesized) if synthesized == SECOND => break true,
                        Ok(_) => {}
                        Err(_) => break false,
                    }
                };
                seen.store(second, Ordering::SeqCst);
            }
        }),
    );
    speaker
        .speak(FIRST.to_owned(), turn("a"), Lang::Fr)
        .unwrap();
    speaker
        .speak(SECOND.to_owned(), turn("a"), Lang::Fr)
        .unwrap();
    speaker.end_turn(turn("a")).unwrap();
    let entries = wait_for(&log, &woken, &ended("a"));
    assert!(
        overlapped.load(Ordering::SeqCst),
        "the second sentence was synthesized during the first: {entries:#?}"
    );
    assert_eq!(
        heard(&entries),
        [started("a"), played(FIRST), played(SECOND), ended("a")]
    );
}

/// Each sentence starts when the previous one ends, though each takes
/// 150 ms to synthesize: a queue that synthesized between sentences would
/// leave 150 ms of silence each time, at least. The limit, 120 ms, sits
/// below that and far above the few milliseconds of a queue that works,
/// with room for a loaded machine that wakes the playback thread late.
#[test]
fn plays_one_sentence_right_after_another() {
    const SYNTHESIS: Duration = Duration::from_millis(150);
    let (starts_tx, starts_rx) = mpsc::channel();
    let (speaker, log, woken) = speaker_with(
        Box::new(|_| std::thread::sleep(SYNTHESIS)),
        Box::new(move |_| {
            if starts_tx.send(Instant::now()).is_err() {
                // The test has its answer.
            }
        }),
    );
    // About 300 ms of sound each with the fake voice's one sample per
    // character at 1 kHz.
    let sentence = "Une phrase assez longue pour durer un moment. ".repeat(6);
    let sound = Duration::from_millis(u64::try_from(sentence.chars().count()).unwrap());
    for _ in 0..3 {
        speaker
            .speak(sentence.clone(), turn("a"), Lang::Fr)
            .unwrap();
    }
    speaker.end_turn(turn("a")).unwrap();
    let entries = wait_for(&log, &woken, &ended("a"));
    assert_eq!(heard(&entries).len(), 5, "{entries:#?}");
    let starts: Vec<Instant> = starts_rx.try_iter().collect();
    assert_eq!(starts.len(), 3);
    for pair in starts.windows(2) {
        let gap = (pair[1] - pair[0]).saturating_sub(sound);
        assert!(
            gap < SYNTHESIS * 4 / 5,
            "{gap:?} of silence between sentences"
        );
    }
}

#[test]
fn each_sentence_is_announced_just_before_its_sound_with_its_index() {
    let (speaker, log, woken) = speaker();
    for text in [FIRST, "…silent…", SECOND] {
        speaker.speak(text.to_owned(), turn("a"), Lang::Fr).unwrap();
    }
    speaker.end_turn(turn("a")).unwrap();
    let entries = wait_for(&log, &woken, &ended("a"));
    // The sentence without sound is never announced; the next one keeps
    // its place in the turn.
    assert_eq!(sentences(&entries), [sentence("a", 0), sentence("a", 2)]);
    let announced = entries.iter().position(|e| *e == sentence("a", 2));
    let sound = entries.iter().position(|e| *e == played(SECOND));
    assert_eq!(announced.map(|at| at + 1), sound, "{entries:#?}");
}

#[test]
fn each_turn_counts_its_sentences_from_zero() {
    let (speaker, log, woken) = speaker();
    speaker
        .speak(FIRST.to_owned(), turn("a"), Lang::Fr)
        .unwrap();
    speaker.end_turn(turn("a")).unwrap();
    speaker
        .speak(SECOND.to_owned(), turn("b"), Lang::Fr)
        .unwrap();
    speaker.end_turn(turn("b")).unwrap();
    let entries = wait_for(&log, &woken, &ended("b"));
    assert_eq!(sentences(&entries), [sentence("a", 0), sentence("b", 0)]);
}

#[test]
fn a_short_sentence_is_spoken_at_once() {
    let (speaker, log, woken) = speaker();
    speaker
        .speak("Oui.".to_owned(), turn("a"), Lang::Fr)
        .unwrap();
    // Heard with no next sentence and no end of turn.
    wait_for(&log, &woken, &played("Oui."));
    speaker
        .speak(FIRST.to_owned(), turn("a"), Lang::Fr)
        .unwrap();
    speaker.end_turn(turn("a")).unwrap();
    let entries = wait_for(&log, &woken, &ended("a"));
    assert_eq!(
        syntheses(&entries),
        [synthesized("Oui."), synthesized(FIRST)]
    );
    assert_eq!(sentences(&entries), [sentence("a", 0), sentence("a", 1)]);
}

#[test]
fn a_blank_sentence_is_not_synthesized_and_keeps_its_index() {
    let (speaker, log, woken) = speaker();
    for text in [" \n", FIRST] {
        speaker.speak(text.to_owned(), turn("a"), Lang::Fr).unwrap();
    }
    speaker.end_turn(turn("a")).unwrap();
    let entries = wait_for(&log, &woken, &ended("a"));
    assert_eq!(syntheses(&entries), [synthesized(FIRST)]);
    assert_eq!(sentences(&entries), [sentence("a", 1)]);
}

#[test]
fn a_new_turn_ends_the_previous_one() {
    let (speaker, log, woken) = speaker();
    speaker
        .speak(FIRST.to_owned(), turn("a"), Lang::Fr)
        .unwrap();
    speaker
        .speak("A new answer.".to_owned(), turn("b"), Lang::En)
        .unwrap();
    speaker.end_turn(turn("b")).unwrap();
    let entries = wait_for(&log, &woken, &ended("b"));
    assert_eq!(
        heard(&entries),
        [
            started("a"),
            played(FIRST),
            ended("a"),
            started("b"),
            played("A new answer."),
            ended("b"),
        ]
    );
    // A late end of the first turn sends no second `tts.ended` (only a
    // harmless `tts.silent`, since playback keeps only the latest heard turn).
    speaker.end_turn(turn("a")).unwrap();
    speaker.shutdown();
    assert_eq!(
        heard(&log.entries()),
        [
            started("a"),
            played(FIRST),
            ended("a"),
            started("b"),
            played("A new answer."),
            ended("b"),
            silent("a"),
        ]
    );
}

#[test]
fn a_sentence_that_fails_is_skipped_and_the_answer_goes_on() {
    let (speaker, log, woken) = speaker();
    speaker
        .speak("This one will fail here.".to_owned(), turn("a"), Lang::En)
        .unwrap();
    speaker
        .speak(SECOND.to_owned(), turn("a"), Lang::Fr)
        .unwrap();
    speaker.end_turn(turn("a")).unwrap();
    let entries = wait_for(&log, &woken, &ended("a"));
    assert_eq!(heard(&entries), [started("a"), played(SECOND), ended("a")]);
}

#[test]
fn a_turn_whose_sentences_all_fail_sends_tts_silent() {
    let (speaker, log, woken) = speaker();
    speaker
        .speak("First sentence will fail.".to_owned(), turn("a"), Lang::En)
        .unwrap();
    speaker
        .speak(
            "Second sentence will fail too.".to_owned(),
            turn("a"),
            Lang::En,
        )
        .unwrap();
    speaker.end_turn(turn("a")).unwrap();
    let entries = wait_for(&log, &woken, &silent("a"));
    speaker.shutdown();
    assert_eq!(heard(&log.entries()), [silent("a")], "{entries:#?}");
}

#[test]
fn a_turn_with_nothing_to_say_sends_tts_silent() {
    let (speaker, log, woken) = speaker();
    speaker.speak("  ".to_owned(), turn("a"), Lang::Fr).unwrap();
    speaker.end_turn(turn("a")).unwrap();
    speaker
        .speak(FIRST.to_owned(), turn("b"), Lang::Fr)
        .unwrap();
    speaker.end_turn(turn("b")).unwrap();
    let entries = wait_for(&log, &woken, &ended("b"));
    assert_eq!(syntheses(&entries), [synthesized(FIRST)]);
    assert_eq!(
        heard(&entries),
        [silent("a"), started("b"), played(FIRST), ended("b")]
    );
}

/// How long the sound may take to stop once the speaker is dropped, on a
/// loaded machine: far below the ten seconds the sentence under way would
/// play, far above the few milliseconds it takes at rest. It is not §6.1's
/// 100 ms (`STOP_BUDGET`), which the sound owes at rest: a loaded machine
/// can wake the playback thread late, and `flaky-result = "fail"` turns
/// one such miss into a CI failure.
const DROP_BUDGET: Duration = Duration::from_secs(1);

#[test]
fn dropping_the_speaker_stops_the_sound_at_once() {
    let (speaker, log, woken) = speaker();
    // Ten seconds of sound.
    let ten_seconds = "x".repeat(10_000);
    speaker
        .speak(ten_seconds.clone(), turn("a"), Lang::Fr)
        .unwrap();
    speaker
        .speak(SECOND.to_owned(), turn("a"), Lang::Fr)
        .unwrap();
    wait_for(&log, &woken, &played(&ten_seconds));
    let dropped = Instant::now();
    drop(speaker);
    // The drop returns at once: it signals the threads, never joins them.
    assert!(
        dropped.elapsed() < STOP_BUDGET,
        "stopped after {:?}",
        dropped.elapsed()
    );
    // The drop does not wait for the threads: the end of the turn tells
    // that the sentence's playback returned.
    wait_for(&log, &woken, &ended("a"));
    let play_ends = log.play_ends();
    assert_eq!(play_ends.len(), 1);
    assert!(
        play_ends[0] - dropped < DROP_BUDGET,
        "the sound stopped {:?} after the drop",
        play_ends[0] - dropped
    );
    assert_eq!(
        heard(&log.entries()),
        [started("a"), played(&ten_seconds), ended("a")],
        "the next sentence is not played"
    );
}

/// Sentences still queued when the speaker is shut down are never heard,
/// so they are not synthesized: `shutdown` waits only for the synthesis in
/// progress.
#[test]
fn dropping_the_speaker_synthesizes_nothing_more() {
    let (speaker, log, woken) = speaker_with(
        Box::new(|text| {
            if text != FIRST {
                std::thread::sleep(Duration::from_millis(200));
            }
        }),
        Box::new(|_| {}),
    );
    speaker
        .speak(FIRST.to_owned(), turn("a"), Lang::Fr)
        .unwrap();
    for text in [SECOND, "Une troisième.", "Une quatrième."] {
        speaker.speak(text.to_owned(), turn("a"), Lang::Fr).unwrap();
    }
    // The first sentence has reached the output (39 ms of sound), and the
    // second one, logged when its synthesis starts, takes 200 ms.
    wait_for(&log, &woken, &played(FIRST));
    wait_for(&log, &woken, &synthesized(SECOND));
    speaker.shutdown();
    assert_eq!(
        syntheses(&log.entries()),
        [synthesized(FIRST), synthesized(SECOND)]
    );
}

#[test]
fn a_sentence_without_sound_sends_tts_silent() {
    let (speaker, log, woken) = speaker();
    speaker
        .speak("…silent…".to_owned(), turn("a"), Lang::Fr)
        .unwrap();
    speaker.end_turn(turn("a")).unwrap();
    speaker
        .speak(FIRST.to_owned(), turn("b"), Lang::Fr)
        .unwrap();
    speaker.end_turn(turn("b")).unwrap();
    let entries = wait_for(&log, &woken, &ended("b"));
    assert_eq!(
        heard(&entries),
        [silent("a"), started("b"), played(FIRST), ended("b")]
    );
}

/// A card's question whose synthesis fails, behind the words of its turn: the
/// answer comes in a window, so the turn's words are over for the listening
/// too, and the turn starts again when it goes on.
#[test]
fn a_question_without_sound_ends_the_words_before_it() {
    let (speaker, log, woken) = speaker();
    let speak = |text: &str, id: &str| speaker.speak(text.to_owned(), turn(id), Lang::Fr);
    speak(FIRST, "t").unwrap();
    speak("…silent…", "q").unwrap();
    speaker.end_turn(turn("q")).unwrap();
    wait_for(&log, &woken, &silent("q"));
    speak(SECOND, "t").unwrap();
    speaker.end_turn(turn("t")).unwrap();
    // The turn says no more after another one: its end is told all the same.
    speak(FIRST, "u").unwrap();
    speaker.end_turn(turn("q2")).unwrap();
    speaker.end_turn(turn("u")).unwrap();
    // Nothing is said of this one: all before it is over.
    speaker.end_turn(turn("last")).unwrap();
    assert_eq!(
        heard(&wait_for(&log, &woken, &silent("last"))),
        [
            started("t"),
            played(FIRST),
            ended("t"),
            silent("q"),
            started("t"),
            played(SECOND),
            ended("t"),
            started("u"),
            played(FIRST),
            ended("u"),
            silent("q2"),
            silent("u"),
            silent("last"),
        ]
    );
}

/// A speaker dropped by an async task gives the thread back at once, even
/// while a synthesis takes long: the turn, a « stop » and the barge-in run
/// on that thread too.
#[tokio::test(flavor = "current_thread")]
async fn dropping_the_speaker_does_not_wait_for_a_synthesis() {
    let (speaker, log, woken) = speaker_with(
        Box::new(|text| {
            if text == SECOND {
                std::thread::sleep(Duration::from_secs(1));
            }
        }),
        Box::new(|_| {}),
    );
    speaker
        .speak(FIRST.to_owned(), turn("a"), Lang::Fr)
        .unwrap();
    speaker
        .speak(SECOND.to_owned(), turn("a"), Lang::Fr)
        .unwrap();
    wait_for(&log, &woken, &synthesized(SECOND));
    let dropped = Instant::now();
    drop(speaker);
    assert!(
        dropped.elapsed() < STOP_BUDGET,
        "the drop held the async thread {:?}",
        dropped.elapsed()
    );
}
