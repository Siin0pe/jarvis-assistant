//! Stopping the sentence queue (`tts.stop`): the sound stops
//! within 100 ms (§6.1), the queue is emptied, and a sentence that comes
//! after the stop is spoken only if its turn started after it (EF-05).

#[path = "support/tts.rs"]
mod tts;

use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use jarvis_protocol::Lang;
use jarvis_voice::Speaker;
use tts::{
    Entry, FIRST, Log, PATIENCE, SECOND, STOP_BUDGET, ended, heard, played, silent, speaker,
    speaker_with, started, synthesized, turn, wait_for,
};

const NEXT: &str = "Une nouvelle réponse, après la coupure.";

/// A speaker whose engine, once it has synthesized `held`, waits for the
/// returned sender before handing the audio over.
fn speaker_holding(held: &'static str) -> (Speaker, Log, Receiver<()>, Sender<()>) {
    let (release, released) = mpsc::channel::<()>();
    let (speaker, log, woken) = speaker_with(
        Box::new(move |text| {
            if text == held && released.recv_timeout(PATIENCE).is_err() {
                // The test failed before releasing the engine.
            }
        }),
        Box::new(|_| {}),
    );
    (speaker, log, woken, release)
}

#[test]
fn stop_cuts_the_sound_within_100_ms_and_nothing_plays_after() {
    let (speaker, log, woken) = speaker();
    // Ten seconds of sound, then a sentence already synthesized and queued.
    let ten_seconds = "x".repeat(10_000);
    speaker
        .speak(ten_seconds.clone(), turn("a"), Lang::Fr)
        .unwrap();
    speaker
        .speak(SECOND.to_owned(), turn("a"), Lang::Fr)
        .unwrap();
    wait_for(&log, &woken, &played(&ten_seconds));
    wait_for(&log, &woken, &synthesized(SECOND));
    let stopped = Instant::now();
    speaker.stop();
    let entries = wait_for(&log, &woken, &ended("a"));
    let play_ends = log.play_ends();
    assert_eq!(play_ends.len(), 1, "{entries:#?}");
    let delay = play_ends[0].saturating_duration_since(stopped);
    assert!(delay < STOP_BUDGET, "the sound stopped after {delay:?}");
    // The end of the turn, and any sentence still queued, must not play.
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(
        heard(&log.entries()),
        [started("a"), played(&ten_seconds), ended("a")],
        "the queued sentence is dropped"
    );
}

/// The core ends its turn after its last sentence, then the user speaks
/// over it: the stop still cuts the sentence playing.
#[test]
fn stop_cuts_a_turn_already_ended_by_the_core() {
    let (speaker, log, woken) = speaker();
    let ten_seconds = "x".repeat(10_000);
    speaker
        .speak(ten_seconds.clone(), turn("a"), Lang::Fr)
        .unwrap();
    speaker.end_turn(turn("a")).unwrap();
    wait_for(&log, &woken, &played(&ten_seconds));
    let stopped = Instant::now();
    speaker.stop();
    let entries = wait_for(&log, &woken, &ended("a"));
    let play_ends = log.play_ends();
    assert_eq!(play_ends.len(), 1, "{entries:#?}");
    let delay = play_ends[0].saturating_duration_since(stopped);
    assert!(delay < STOP_BUDGET, "the sound stopped after {delay:?}");
}

/// A sentence of the stopped turn that reaches the queue just after the
/// stop (the core has started sending it) is never heard; the
/// next turn's sentences are.
#[test]
fn a_sentence_of_a_stopped_turn_is_dropped_but_a_new_turn_speaks() {
    let (speaker, log, woken) = speaker();
    speaker
        .speak(FIRST.to_owned(), turn("a"), Lang::Fr)
        .unwrap();
    wait_for(&log, &woken, &played(FIRST));
    speaker.stop();
    speaker
        .speak(SECOND.to_owned(), turn("a"), Lang::Fr)
        .unwrap();
    speaker.end_turn(turn("a")).unwrap();
    speaker.speak(NEXT.to_owned(), turn("b"), Lang::Fr).unwrap();
    speaker.end_turn(turn("b")).unwrap();
    let entries = wait_for(&log, &woken, &ended("b"));
    assert!(
        !entries.contains(&synthesized(SECOND)),
        "a sentence of a stopped turn is not even synthesized: {entries:#?}"
    );
    assert_eq!(
        heard(&entries),
        [
            started("a"),
            played(FIRST),
            ended("a"),
            started("b"),
            played(NEXT),
            ended("b"),
        ]
    );
}

/// `speech.stop` silences the answer, not the turn: the turn's later
/// sentences stay silent, even after a second stop.
#[test]
fn a_stopped_turn_stays_silent_until_its_end() {
    let (speaker, log, woken) = speaker();
    speaker
        .speak(FIRST.to_owned(), turn("a"), Lang::Fr)
        .unwrap();
    wait_for(&log, &woken, &played(FIRST));
    speaker.stop();
    speaker
        .speak(SECOND.to_owned(), turn("a"), Lang::Fr)
        .unwrap();
    speaker.stop();
    speaker
        .speak(
            "Et encore une phrase du même tour.".to_owned(),
            turn("a"),
            Lang::Fr,
        )
        .unwrap();
    speaker.end_turn(turn("a")).unwrap();
    speaker.speak(NEXT.to_owned(), turn("b"), Lang::Fr).unwrap();
    let entries = wait_for(&log, &woken, &played(NEXT));
    assert_eq!(
        heard(&entries),
        [
            started("a"),
            played(FIRST),
            ended("a"),
            started("b"),
            played(NEXT),
        ]
    );
}

/// The audio of a sentence whose synthesis was under way at the stop comes
/// late: it is dropped, and its turn sends no event.
#[test]
fn late_audio_of_a_cancelled_sentence_is_dropped() {
    let (speaker, log, woken, release_tx) = speaker_holding(FIRST);
    speaker
        .speak(FIRST.to_owned(), turn("a"), Lang::Fr)
        .unwrap();
    wait_for(&log, &woken, &synthesized(FIRST));
    speaker.stop();
    release_tx.send(()).unwrap();
    speaker.speak(NEXT.to_owned(), turn("b"), Lang::Fr).unwrap();
    speaker.end_turn(turn("b")).unwrap();
    let entries = wait_for(&log, &woken, &ended("b"));
    assert_eq!(heard(&entries), [started("b"), played(NEXT), ended("b")]);
}

/// A stop with nothing to say changes nothing for the next turn.
#[test]
fn stop_while_silent_sends_no_event() {
    let (speaker, log, woken) = speaker();
    speaker.stop();
    speaker.speak(NEXT.to_owned(), turn("b"), Lang::Fr).unwrap();
    speaker.end_turn(turn("b")).unwrap();
    let entries = wait_for(&log, &woken, &ended("b"));
    assert_eq!(heard(&entries), [started("b"), played(NEXT), ended("b")]);
}

/// Sentences sent from one thread while another stops: whatever the
/// interleaving, nothing of the stopped turn plays once `stop` returned.
#[test]
fn nothing_of_the_stopped_turn_plays_after_stop_returns() {
    let (speaker, log, woken) = speaker();
    let speaker = std::sync::Arc::new(speaker);
    let sender = {
        let speaker = std::sync::Arc::clone(&speaker);
        std::thread::spawn(move || {
            for index in 0..200 {
                speaker
                    .speak(
                        format!("Phrase numéro {index} du tour."),
                        turn("a"),
                        Lang::Fr,
                    )
                    .unwrap();
            }
        })
    };
    wait_for(&log, &woken, &played("Phrase numéro 0 du tour."));
    speaker.stop();
    let stopped = log.entries().len();
    sender.join().unwrap();
    speaker.end_turn(turn("a")).unwrap();
    speaker.speak(NEXT.to_owned(), turn("b"), Lang::Fr).unwrap();
    speaker.end_turn(turn("b")).unwrap();
    let entries = wait_for(&log, &woken, &ended("b"));
    let after: Vec<&Entry> = entries[stopped..]
        .iter()
        .filter(|entry| matches!(entry, Entry::Played(_)))
        .collect();
    assert_eq!(after, [&played(NEXT)], "{entries:#?}");
}

/// `tts.ended` follows the stop within 100 ms, even while the engine is
/// busy with the next sentence and cannot be interrupted.
#[test]
fn tts_ended_does_not_wait_for_a_synthesis_under_way() {
    let (speaker, log, woken, release_tx) = speaker_holding(SECOND);
    speaker
        .speak(FIRST.to_owned(), turn("a"), Lang::Fr)
        .unwrap();
    speaker
        .speak(SECOND.to_owned(), turn("a"), Lang::Fr)
        .unwrap();
    // The first sentence plays (39 ms) while the second one is held in the
    // engine.
    wait_for(&log, &woken, &played(FIRST));
    wait_for(&log, &woken, &synthesized(SECOND));
    let stopped = Instant::now();
    speaker.stop();
    wait_for(&log, &woken, &ended("a"));
    let delay = stopped.elapsed();
    release_tx.send(()).unwrap();
    assert!(
        delay < STOP_BUDGET,
        "tts.ended came {delay:?} after the stop"
    );
    speaker.shutdown();
    assert_eq!(
        heard(&log.entries()),
        [started("a"), played(FIRST), ended("a")]
    );
}

/// A stop after `end_turn` and before the first sound sends `tts.silent`
/// alone, so the core releases the answer text.
#[test]
fn stop_after_end_turn_before_first_sound_sends_tts_silent() {
    let (speaker, log, woken, release_tx) = speaker_holding(FIRST);
    speaker
        .speak(FIRST.to_owned(), turn("a"), Lang::Fr)
        .unwrap();
    speaker.end_turn(turn("a")).unwrap();
    wait_for(&log, &woken, &synthesized(FIRST));
    speaker.stop();
    release_tx.send(()).unwrap();
    let entries = wait_for(&log, &woken, &silent("a"));
    speaker.shutdown();
    assert_eq!(heard(&log.entries()), [silent("a")], "{entries:#?}");
}

/// A stop before the first sound followed by `end_turn` sends `tts.silent`
/// alone.
#[test]
fn stop_before_first_sound_then_end_turn_sends_tts_silent() {
    let (speaker, log, woken, release_tx) = speaker_holding(FIRST);
    speaker
        .speak(FIRST.to_owned(), turn("a"), Lang::Fr)
        .unwrap();
    wait_for(&log, &woken, &synthesized(FIRST));
    speaker.stop();
    speaker.end_turn(turn("a")).unwrap();
    release_tx.send(()).unwrap();
    let entries = wait_for(&log, &woken, &silent("a"));
    speaker.shutdown();
    assert_eq!(heard(&log.entries()), [silent("a")], "{entries:#?}");
}

/// A turn that already sounded before a stop sends `tts.ended` and never
/// `tts.silent` when its `end_turn` arrives.
#[test]
fn a_turn_already_heard_then_cut_sends_no_tts_silent() {
    let (speaker, log, woken) = speaker();
    let ten_seconds = "x".repeat(10_000);
    speaker
        .speak(ten_seconds.clone(), turn("a"), Lang::Fr)
        .unwrap();
    speaker.end_turn(turn("a")).unwrap();
    wait_for(&log, &woken, &played(&ten_seconds));
    speaker.stop();
    wait_for(&log, &woken, &ended("a"));
    speaker.shutdown();
    assert_eq!(
        heard(&log.entries()),
        [started("a"), played(&ten_seconds), ended("a")]
    );
}

/// `stop_turn` keeps a turn silent even before its very first sentence
/// reaches the speaker, while the next turn speaks uncut and no `tts.silent`
/// fires when the stopped turn finishes draining (ADR-0241).
#[test]
fn stop_turn_drops_a_late_first_sentence_without_cutting_the_next_turn() {
    let (speaker, log, woken) = speaker();
    speaker.stop_turn(turn("a"));
    // First sentence of the stopped turn arrives late: dropped before synthesis.
    speaker
        .speak(FIRST.to_owned(), turn("a"), Lang::Fr)
        .unwrap();
    speaker.speak(NEXT.to_owned(), turn("b"), Lang::Fr).unwrap();
    speaker.end_turn(turn("b")).unwrap();
    speaker.end_turn(turn("a")).unwrap();
    let entries = wait_for(&log, &woken, &ended("b"));
    speaker.shutdown();
    assert!(
        !entries.contains(&synthesized(FIRST)),
        "a late first sentence of a stopped turn must not be synthesized: {entries:#?}"
    );
    assert_eq!(
        heard(&log.entries()),
        [started("b"), played(NEXT), ended("b")]
    );
}

/// The task of a stopped turn that spoke may end while the next one speaks:
/// whichever way its end is told, the next turn's speech goes on.
#[test]
fn the_late_end_of_a_stopped_turn_leaves_the_next_one_speaking() {
    let (speaker, log, woken) = speaker();
    speaker
        .speak(FIRST.to_owned(), turn("a"), Lang::Fr)
        .unwrap();
    wait_for(&log, &woken, &played(FIRST));
    speaker.stop_turn(turn("a"));
    speaker.speak(NEXT.to_owned(), turn("b"), Lang::Fr).unwrap();
    wait_for(&log, &woken, &played(NEXT));
    // The task tells it, then the core.
    speaker.end_turn(turn("a")).unwrap();
    speaker.release_turn(turn("a")).unwrap();
    speaker.speak(NEXT.to_owned(), turn("b"), Lang::Fr).unwrap();
    speaker.end_turn(turn("b")).unwrap();
    wait_for(&log, &woken, &ended("b"));
    speaker.shutdown();
    let seen: Vec<_> = heard(&log.entries())
        .into_iter()
        .filter(|entry| [started("b"), ended("b")].contains(entry))
        .collect();
    assert_eq!(seen, [started("b"), ended("b")]);
}
