//! The short answers' recovery through the endpointer, a chunk
//! per block, the first three at once while Jarvis speaks.

use jarvis_protocol::{Lang, VoiceEvent};

use super::Endpointer;
use super::tests::{MS, end, endpointer, engine, feed, fin, finals, run, start, utterance};
use crate::answer::JarvisVoice;
use crate::speech::SpeechEvent;
use crate::stt::{ScriptedStt, ShortWord};

/// Feeds `total_ms` of audio in 10 ms blocks, a loud tone from `word_ms.0`
/// to `word_ms.1` and silence elsewhere, as [`run`] does.
fn run_word(
    endpointer: &mut Endpointer<ScriptedStt>,
    total_ms: u64,
    word_ms: (u64, u64),
    events: &[(u64, SpeechEvent)],
) -> Vec<(u64, VoiceEvent)> {
    finals(feed(endpointer, 0, total_ms, word_ms, events))
}

/// A recognizer that gives no text for any audio, and hears `short` in the
/// takes transcribed on their own.
fn silent_engine(short: &[&str]) -> ScriptedStt {
    engine(Vec::new(), 300, 800).hearing_short(short)
}

/// « oui » said from 1 s to 1.3 s: the detector reports its start at 1.25 s
/// and its end at 1.8 s.
const OUI: (u64, u64) = (1_000, 1_300);

fn oui_events() -> [(u64, SpeechEvent); 2] {
    [start(OUI.0), end(OUI.1 + 500)]
}

#[test]
fn a_short_answer_without_text_gives_its_final_at_the_end_of_speech() {
    let mut endpointer = endpointer(silent_engine(&["Ouais."]), Lang::Fr);
    endpointer.recover_short_words(Some(ShortWord::Answer(JarvisVoice::Finished)));
    let finals = run_word(&mut endpointer, 5_000, OUI, &oui_events());
    // When an utterance with text would end (800 ms + 250 ms after the
    // speech), with the speech's end, in the user's language; and nothing
    // more once the recognizer's own silence passes.
    assert_eq!(finals, [(2_350, fin("oui", Lang::Fr, 1_000..1_300))]);
    // The word and its 100 ms margins, transcribed once; the stream that
    // held it dropped, so its text cannot come as a second final.
    assert_eq!(
        endpointer.engine().short_takes(),
        [usize::try_from(500 * MS).unwrap()]
    );
    assert_eq!(endpointer.engine().resets(), 1);
    // Heard in the user's language, which the final carries.
    assert_eq!(endpointer.engine().short_langs(), [Lang::Fr]);
}

#[test]
fn while_jarvis_speaks_only_stop_gives_a_final() {
    let mut endpointer = endpointer(silent_engine(&["oui", "Stop !"]), Lang::En);
    endpointer.recover_short_words(Some(ShortWord::Answer(JarvisVoice::Speaking)));
    assert_eq!(run_word(&mut endpointer, 3_000, OUI, &oui_events()), []);
    // A new take, as after a silence the stream was not fed.
    endpointer.reset();
    let finals = run_word(&mut endpointer, 3_000, OUI, &oui_events());
    assert_eq!(finals, [(2_350, fin("stop", Lang::En, 1_000..1_300))]);
    assert_eq!(endpointer.engine().short_langs(), [Lang::En, Lang::En]);
}

/// Jarvis's echo gives text a moment later, which ends the
/// utterance and drops the take: while he speaks, a take is decoded in the
/// block that starts it.
#[test]
fn while_jarvis_speaks_a_take_is_over_in_the_block_that_starts_it() {
    let mut endpointer = endpointer(silent_engine(&["Stop !"]).holding_short(2), Lang::Fr);
    endpointer.recover_short_words(Some(ShortWord::Answer(JarvisVoice::Speaking)));
    let finals = run_word(&mut endpointer, 3_000, OUI, &oui_events());
    assert_eq!(finals, [(2_350, fin("stop", Lang::Fr, 1_000..1_300))]);
    assert_eq!(endpointer.engine().short_steps(), 3);
}

/// Three pieces at most at once, so the microphone's ring holds what comes
/// meanwhile; then a piece per block, as always.
#[test]
fn a_longer_take_goes_on_a_piece_per_block_after_three() {
    let mut endpointer = endpointer(silent_engine(&["Stop !"]).holding_short(5), Lang::Fr);
    endpointer.recover_short_words(Some(ShortWord::Answer(JarvisVoice::Speaking)));
    let finals = run_word(&mut endpointer, 3_000, OUI, &oui_events());
    assert_eq!(finals, [(2_380, fin("stop", Lang::Fr, 1_000..1_300))]);
    assert_eq!(endpointer.engine().short_steps(), 6);
}

/// So the echo filter can drop it when Jarvis has just said it.
#[test]
fn a_recovered_arrete_stays_arrete_in_its_final() {
    let mut endpointer = endpointer(silent_engine(&["Arrête, arrête"]), Lang::Fr);
    endpointer.recover_short_words(Some(ShortWord::Answer(JarvisVoice::Speaking)));
    let finals = run_word(&mut endpointer, 3_000, OUI, &oui_events());
    assert_eq!(finals, [(2_350, fin("arrête", Lang::Fr, 1_000..1_300))]);
}

#[test]
fn short_answers_are_not_recovered_unless_asked() {
    let mut endpointer = endpointer(silent_engine(&["oui"]), Lang::Fr);
    assert_eq!(run_word(&mut endpointer, 5_000, OUI, &oui_events()), []);
    endpointer.reset();
    endpointer.recover_short_words(Some(ShortWord::Answer(JarvisVoice::Finished)));
    endpointer.recover_short_words(None);
    assert_eq!(run_word(&mut endpointer, 5_000, OUI, &oui_events()), []);
    assert_eq!(endpointer.engine().short_takes(), [0_usize; 0]);
}

#[test]
fn a_short_noise_gives_no_final() {
    // The take is transcribed, but no word comes out, or none that is an
    // answer.
    let mut endpointer = endpointer(silent_engine(&["", "euh"]), Lang::Fr);
    endpointer.recover_short_words(Some(ShortWord::Answer(JarvisVoice::Finished)));
    assert_eq!(run_word(&mut endpointer, 5_000, OUI, &oui_events()), []);
    endpointer.reset();
    assert_eq!(run_word(&mut endpointer, 5_000, OUI, &oui_events()), []);
    assert_eq!(endpointer.engine().short_takes().len(), 2);
}

#[test]
fn speech_with_text_is_never_transcribed_again() {
    let stt =
        engine(vec![utterance("oui", Some(Lang::Fr), 1_000)], 300, 10_000).hearing_short(&["non"]);
    let mut endpointer = endpointer(stt, Lang::Fr);
    endpointer.recover_short_words(Some(ShortWord::Answer(JarvisVoice::Finished)));
    let finals = run_word(&mut endpointer, 5_000, OUI, &oui_events());
    assert_eq!(finals, [(2_350, fin("oui", Lang::Fr, 1_000..1_300))]);
    assert_eq!(endpointer.engine().short_takes(), [0_usize; 0]);
}

#[test]
fn a_short_answer_that_goes_on_after_a_pause_is_one_request() {
    // « Non… » from 1 s to 1.3 s, then 600 ms later « mets plutôt un
    // minuteur », whose words the stream gives from 2.1 s.
    let stt = engine(
        vec![utterance(
            "non mets plutôt un minuteur",
            Some(Lang::Fr),
            2_100,
        )],
        300,
        10_000,
    )
    .hearing_short(&["non"]);
    let mut endpointer = endpointer(stt, Lang::Fr);
    endpointer.recover_short_words(Some(ShortWord::Answer(JarvisVoice::Finished)));
    let events = [start(OUI.0), end(OUI.1 + 500), start(1_900), end(3_800)];
    let finals = run_word(&mut endpointer, 6_000, (OUI.0, 3_300), &events);
    assert_eq!(
        finals,
        [(
            4_350,
            fin("non mets plutôt un minuteur", Lang::Fr, 1_000..3_300)
        )]
    );
    assert_eq!(endpointer.engine().short_takes(), [0_usize; 0]);
}

#[test]
fn a_failed_short_transcription_drops_the_utterance_and_the_stream() {
    let stt = silent_engine(&[]).failing_short();
    let mut endpointer = endpointer(stt, Lang::Fr);
    endpointer.recover_short_words(Some(ShortWord::Answer(JarvisVoice::Finished)));
    let results = feed(&mut endpointer, 0, 5_000, OUI, &oui_events());
    let errors = results.iter().filter(|(_, result)| result.is_err()).count();
    assert!(
        results
            .iter()
            .all(|(_, result)| matches!(result, Ok(None) | Err(_)))
    );
    // One error, when the utterance would end; the stream was reset and the
    // utterance dropped, so it is not tried again.
    assert_eq!(errors, 1);
    assert_eq!(endpointer.engine().resets(), 1);
    assert_eq!(endpointer.engine().short_takes().len(), 1);
}

/// Blocks a held short transcription stays pending: 300 ms of 10 ms blocks.
const HELD_STEPS: usize = 30;

#[test]
fn the_stream_goes_on_while_a_held_short_take_is_transcribed() {
    let stt = silent_engine(&["Stop !"]).holding_short(HELD_STEPS);
    let mut endpointer = endpointer(stt, Lang::Fr);
    endpointer.recover_short_words(Some(ShortWord::Answer(JarvisVoice::Finished)));
    let results = feed(&mut endpointer, 0, 5_000, OUI, &oui_events());
    // Every block returned and was given to the stream while the take was
    // held: one step of it per block, never all of them in one.
    assert_eq!(results.len(), 500);
    assert_eq!(
        endpointer.engine().accepted(),
        usize::try_from(5_000 * MS).unwrap()
    );
    assert_eq!(endpointer.engine().short_steps(), HELD_STEPS + 1);
    // The final comes in the block whose step ended the take: 300 ms after
    // the recovery started at 2.35 s, with the speech's own end.
    assert_eq!(
        finals(results),
        [(2_650, fin("stop", Lang::Fr, 1_000..1_300))]
    );
}

#[test]
fn a_noise_heard_while_a_stop_is_decoded_does_not_drop_it() {
    let stt = silent_engine(&["stop"]).holding_short(HELD_STEPS);
    let mut endpointer = endpointer(stt, Lang::Fr);
    endpointer.recover_short_words(Some(ShortWord::Answer(JarvisVoice::Speaking)));
    // The take starts at 2.35 s; a cough, with no text, is reported at
    // 2.5 s.
    let events = [start(OUI.0), end(OUI.1 + 500), start(2_250), end(2_900)];
    let finals = run_word(&mut endpointer, 5_000, OUI, &events);
    assert_eq!(finals, [(2_630, fin("stop", Lang::Fr, 1_000..1_300))]);
}

#[test]
fn a_short_word_said_again_after_a_take_that_gave_nothing_is_tried_in_turn() {
    // « non » unheard, said again from 2.5 s to 2.8 s while its take is
    // decoded (until 2.95 s).
    let stt = silent_engine(&["", "non"]).holding_short(2 * HELD_STEPS);
    let mut endpointer = endpointer(stt, Lang::Fr);
    endpointer.recover_short_words(Some(ShortWord::Answer(JarvisVoice::Finished)));
    let events = [start(OUI.0), end(OUI.1 + 500), start(2_500), end(3_300)];
    let finals = run_word(&mut endpointer, 6_000, (OUI.0, 2_800), &events);
    // The second take starts 1.05 s after the second word, and its own
    // speech is cut: the loud part from 1 s to 2.8 s is too long a word.
    assert_eq!(finals, [(4_450, fin("non", Lang::Fr, 2_500..2_800))]);
    assert_eq!(
        endpointer.engine().short_takes(),
        [usize::try_from(500 * MS).unwrap(); 2]
    );
}

#[test]
fn a_request_heard_while_a_take_is_decoded_wins_over_the_answer() {
    // « non » unheard; « mets un minuteur » from 2.4 s, its words given
    // from 2.8 s, after the detector reported it (2.65 s), while the take
    // of « non » is decoded until 2.95 s.
    let stt = engine(
        vec![utterance("mets un minuteur", Some(Lang::Fr), 2_800)],
        300,
        10_000,
    )
    .hearing_short(&["non"])
    .holding_short(2 * HELD_STEPS);
    let mut endpointer = endpointer(stt, Lang::Fr);
    endpointer.recover_short_words(Some(ShortWord::Answer(JarvisVoice::Finished)));
    let events = [start(OUI.0), end(OUI.1 + 500), start(2_400), end(3_900)];
    let finals = run_word(&mut endpointer, 6_000, (OUI.0, 3_400), &events);
    assert_eq!(
        finals,
        [(4_450, fin("mets un minuteur", Lang::Fr, 1_000..3_400))]
    );
}

#[test]
fn stopping_the_recovery_drops_the_short_take_under_way() {
    let stt = silent_engine(&["oui"]).holding_short(HELD_STEPS);
    let mut endpointer = endpointer(stt, Lang::Fr);
    endpointer.recover_short_words(Some(ShortWord::Answer(JarvisVoice::Finished)));
    assert_eq!(run_word(&mut endpointer, 2_400, OUI, &oui_events()), []);
    let steps = endpointer.engine().short_steps();
    assert_eq!(steps, 6);
    endpointer.recover_short_words(None);
    assert_eq!(run(&mut endpointer, 2_400, 2_000, &[]), []);
    assert_eq!(endpointer.engine().short_steps(), steps);
}

#[test]
fn a_held_take_is_read_with_the_voice_it_has_once_over() {
    // « oui » asked while Jarvis speaks, over once he has finished: it
    // counts.
    let stt = silent_engine(&["oui"]).holding_short(HELD_STEPS);
    let mut endpointer = endpointer(stt, Lang::Fr);
    endpointer.recover_short_words(Some(ShortWord::Answer(JarvisVoice::Speaking)));
    assert_eq!(run_word(&mut endpointer, 2_400, OUI, &oui_events()), []);
    endpointer.recover_short_words(Some(ShortWord::Answer(JarvisVoice::Finished)));
    let finals = run(&mut endpointer, 2_400, 2_000, &[]);
    assert_eq!(finals, [(2_630, fin("oui", Lang::Fr, 1_000..1_300))]);
}
