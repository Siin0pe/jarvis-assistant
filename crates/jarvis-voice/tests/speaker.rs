//! The sentence queue with a fake engine and a fake audio output: order of
//! the sentences, playback without a gap, and the voice events (JAR-100).

#[path = "support/tts.rs"]
mod tts;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use jarvis_protocol::Lang;
use tts::{
    Entry, PATIENCE, ended, played, speaker, speaker_with, started, synthesized, turn, wait_for,
};

const FIRST: &str = "Voici la première phrase de la réponse.";
const SECOND: &str = "Et voici la deuxième, juste après.";

/// The log without the syntheses: what is heard and the events.
fn heard(entries: &[Entry]) -> Vec<Entry> {
    entries
        .iter()
        .filter(|entry| !matches!(entry, Entry::Synthesized(_)))
        .cloned()
        .collect()
}

fn syntheses(entries: &[Entry]) -> Vec<Entry> {
    entries
        .iter()
        .filter(|entry| matches!(entry, Entry::Synthesized(_)))
        .cloned()
        .collect()
}

#[test]
fn plays_the_whole_answer_in_order_between_its_events() {
    let (speaker, log, woken) = speaker(0);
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
    let (speaker, log, woken) = speaker(0);
    speaker
        .speak(FIRST.to_owned(), turn("a"), Lang::Fr)
        .unwrap();
    // The answer goes on: no other sentence and no end of turn yet.
    let entries = wait_for(&log, &woken, &played(FIRST));
    assert_eq!(
        entries,
        [synthesized(FIRST), started("a"), played(FIRST)],
        "tts.started just before the first sound"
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
        0,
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

#[test]
fn plays_one_sentence_right_after_another() {
    let (speaker, log, woken) = speaker(0);
    // About 300 ms of sound each with the fake voice's one sample per
    // character at 1 kHz.
    let sentence = "Une phrase assez longue pour durer un moment. ".repeat(6);
    let asked = Instant::now();
    for _ in 0..3 {
        speaker
            .speak(sentence.clone(), turn("a"), Lang::Fr)
            .unwrap();
    }
    speaker.end_turn(turn("a")).unwrap();
    let entries = wait_for(&log, &woken, &ended("a"));
    let total = asked.elapsed();
    assert_eq!(heard(&entries).len(), 5, "{entries:#?}");
    let sound = Duration::from_millis(3 * u64::try_from(sentence.chars().count()).unwrap());
    // Each sentence starts when the previous one ends: the whole answer
    // lasts its sound, give or take the scheduler.
    assert!(
        total >= sound && total < sound + Duration::from_millis(300),
        "{total:?} for {sound:?} of sound"
    );
}

#[test]
fn a_short_sentence_is_spoken_with_the_next_one() {
    let (speaker, log, woken) = speaker(15);
    speaker
        .speak("Oui.".to_owned(), turn("a"), Lang::Fr)
        .unwrap();
    speaker
        .speak(FIRST.to_owned(), turn("a"), Lang::Fr)
        .unwrap();
    speaker
        .speak("Voilà.".to_owned(), turn("a"), Lang::Fr)
        .unwrap();
    speaker.end_turn(turn("a")).unwrap();
    let entries = wait_for(&log, &woken, &ended("a"));
    let joined = format!("Oui. {FIRST}");
    assert_eq!(
        syntheses(&entries),
        [synthesized(&joined), synthesized("Voilà.")],
        "the last short sentence is spoken at the end of its turn"
    );
    assert_eq!(
        heard(&entries),
        [started("a"), played(&joined), played("Voilà."), ended("a")]
    );
}

#[test]
fn a_new_turn_ends_the_previous_one() {
    let (speaker, log, woken) = speaker(0);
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
    // A late end of the first turn changes nothing.
    speaker.end_turn(turn("a")).unwrap();
    drop(speaker);
    assert_eq!(heard(&log.entries()).len(), 6, "{:#?}", log.entries());
}

#[test]
fn a_sentence_that_fails_is_skipped_and_the_answer_goes_on() {
    let (speaker, log, woken) = speaker(0);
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
fn a_turn_with_nothing_to_say_sends_no_event() {
    let (speaker, log, woken) = speaker(0);
    speaker.speak("  ".to_owned(), turn("a"), Lang::Fr).unwrap();
    speaker.end_turn(turn("a")).unwrap();
    speaker
        .speak(FIRST.to_owned(), turn("b"), Lang::Fr)
        .unwrap();
    speaker.end_turn(turn("b")).unwrap();
    let entries = wait_for(&log, &woken, &ended("b"));
    assert_eq!(heard(&entries), [started("b"), played(FIRST), ended("b")]);
}

#[test]
fn dropping_the_speaker_stops_the_sound_at_once() {
    let (speaker, log, woken) = speaker(0);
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
    assert!(
        dropped.elapsed() < PATIENCE / 5,
        "stopped after {:?}",
        dropped.elapsed()
    );
    assert_eq!(
        heard(&log.entries()),
        [started("a"), played(&ten_seconds), ended("a")],
        "the next sentence is not played"
    );
}
