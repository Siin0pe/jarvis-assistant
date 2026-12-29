use super::*;
use crate::stt::ScriptedStt;

const MS: usize = SAMPLE_RATE as usize / 1_000;

fn tone(ms: usize) -> impl Iterator<Item = f32> {
    (0..ms * MS).map(|i| if i % 2 == 0 { 0.3 } else { -0.3 })
}

/// `ms` of a loud tone between 200 ms of silence on each side.
fn take(ms: usize) -> Vec<f32> {
    let mut audio = vec![0.0; 200 * MS];
    audio.extend(tone(ms));
    audio.extend(vec![0.0; 200 * MS]);
    audio
}

fn engine(heard: &[&str]) -> ScriptedStt {
    ScriptedStt::new(
        Vec::new(),
        Duration::from_millis(100),
        Duration::from_millis(100),
    )
    .hearing_short(heard)
}

fn position(ms: usize) -> u64 {
    (ms * MS) as u64
}

/// The answer the speech `speech` of `short` says, transcribed to its
/// end, in French.
fn recover_in(
    short: &mut ShortTake,
    engine: &mut ScriptedStt,
    voice: JarvisVoice,
    speech: Range<u64>,
) -> Option<ShortAnswer> {
    engine.start_short(short.word(speech)?, Lang::Fr);
    loop {
        if let ShortStep::Done(heard) = engine.step_short().unwrap() {
            return heard.and_then(|heard| short_answer(&heard, Lang::Fr, voice));
        }
    }
}

/// `audio` alone in a take, all of it speech.
fn recover(engine: &mut ScriptedStt, audio: &[f32], voice: JarvisVoice) -> Option<ShortAnswer> {
    let mut short = ShortTake::default();
    short.push(audio, audio.len() as u64);
    recover_in(&mut short, engine, voice, 0..audio.len() as u64)
}

#[test]
fn a_short_take_is_transcribed_alone_with_little_silence() {
    let mut stt = engine(&["Oui."]);
    assert_eq!(
        recover(&mut stt, &take(300), JarvisVoice::Finished),
        Some(ShortAnswer::Yes)
    );
    // The loud part and 100 ms on each side: 500 ms of the take's 700.
    assert_eq!(stt.short_takes(), [500 * MS]);
    assert_eq!(stt.short_langs(), [Lang::Fr]);
}

#[test]
fn while_jarvis_speaks_only_stop_is_recovered() {
    let mut stt = engine(&["Ouais", "Stop !"]);
    assert_eq!(recover(&mut stt, &take(300), JarvisVoice::Speaking), None);
    assert_eq!(
        recover(&mut stt, &take(300), JarvisVoice::Speaking),
        Some(ShortAnswer::Stop)
    );
}

#[test]
fn while_jarvis_speaks_unsaid_stops_are_recovered_with_their_word_and_not_when_silent() {
    for (heard, expected) in [
        ("Attends, attends.", "attends"),
        ("Tais-toi !", "tais-toi"),
        ("Chut, chut.", "chut"),
    ] {
        let mut stt = engine(&[heard]);
        let mut recovery = ShortRecovery::new(ShortWord::Answer(JarvisVoice::Speaking));
        let audio = take(300);
        recovery.push(&audio, audio.len() as u64);
        recovery.start(&mut stt, 0..position(700), Lang::Fr);
        assert_eq!(
            recovery.step(&mut stt, Lang::Fr).unwrap(),
            Some(Recovered {
                word: expected,
                speech_end: position(700),
            }),
            "{heard}"
        );

        let mut silent_stt = engine(&[heard]);
        assert_eq!(
            recover(&mut silent_stt, &take(300), JarvisVoice::Finished),
            None,
            "{heard}"
        );
    }
    let mut stt = engine(&["Silence.", "Chute."]);
    assert_eq!(recover(&mut stt, &take(300), JarvisVoice::Speaking), None);
    assert_eq!(recover(&mut stt, &take(300), JarvisVoice::Speaking), None);
}

#[test]
fn a_click_a_long_take_or_silence_is_not_transcribed() {
    let mut stt = engine(&["oui", "oui", "oui"]);
    for audio in [take(50), take(1_600), vec![0.0; 500 * MS]] {
        assert_eq!(recover(&mut stt, &audio, JarvisVoice::Finished), None);
    }
    assert_eq!(stt.short_takes(), [0_usize; 0]);
}

#[test]
fn words_that_are_no_short_answer_or_no_word_give_nothing() {
    let mut stt = engine(&["Mets un minuteur", ""]);
    assert_eq!(recover(&mut stt, &take(300), JarvisVoice::Finished), None);
    assert_eq!(recover(&mut stt, &take(300), JarvisVoice::Finished), None);
    assert_eq!(stt.short_takes().len(), 2);
}

#[test]
fn only_the_speech_is_read_not_the_sound_before_it() {
    // Jarvis's echo, loud, until 1.5 s; silence; « stop » from 2 s to
    // 2.3 s, which the detector placed there.
    let mut audio: Vec<f32> = tone(1_500).collect();
    audio.extend(vec![0.0; 500 * MS]);
    audio.extend(tone(300));
    audio.extend(vec![0.0; 500 * MS]);
    let mut short = ShortTake::default();
    // In two blocks, as the listening thread reads them.
    let half = audio.len() / 2;
    short.push(&audio[..half], half as u64);
    short.push(&audio[half..], audio.len() as u64);
    let mut stt = engine(&["stop", "stop"]);
    let speech = position(2_000)..position(2_300);
    assert_eq!(
        recover_in(&mut short, &mut stt, JarvisVoice::Speaking, speech),
        Some(ShortAnswer::Stop)
    );
    assert_eq!(stt.short_takes(), [500 * MS]);
    // The whole audio as speech: its loud part is too long.
    let all = 0..audio.len() as u64;
    assert_eq!(
        recover_in(&mut short, &mut stt, JarvisVoice::Speaking, all),
        None
    );
}

#[test]
fn only_the_last_seconds_are_kept_and_a_gap_starts_afresh() {
    let mut short = ShortTake::default();
    short.push(&vec![0.0; 4_000 * MS], position(4_000));
    assert_eq!(short.audio.len(), 3_000 * MS);
    // Audio from after a gap replaces what was kept.
    short.push(&take(300), position(10_000));
    assert_eq!(short.audio.len(), 700 * MS);
    let mut stt = engine(&["non"]);
    let speech = position(9_300)..position(10_000);
    assert_eq!(
        recover_in(&mut short, &mut stt, JarvisVoice::Finished, speech),
        Some(ShortAnswer::No)
    );
    // Speech that is no longer kept gives nothing.
    assert_eq!(
        recover_in(
            &mut short,
            &mut stt,
            JarvisVoice::Finished,
            0..position(1_000)
        ),
        None
    );
}

#[test]
fn a_recovery_steps_until_its_take_is_over_and_reads_it_then() {
    let mut stt = engine(&["stop"]).holding_short(2);
    let mut recovery = ShortRecovery::new(ShortWord::Answer(JarvisVoice::Speaking));
    let audio = take(300);
    recovery.push(&audio, audio.len() as u64);
    assert_eq!(recovery.step(&mut stt, Lang::Fr).unwrap(), None);
    recovery.start(&mut stt, 0..position(700), Lang::Fr);
    assert!(recovery.under_way());
    for _ in 0..2 {
        assert_eq!(recovery.step(&mut stt, Lang::Fr).unwrap(), None);
    }
    assert_eq!(
        recovery.step(&mut stt, Lang::Fr).unwrap(),
        Some(Recovered {
            word: "stop",
            speech_end: position(700),
        })
    );
    assert!(!recovery.under_way());
    assert_eq!(stt.short_steps(), 3);
}

#[test]
fn a_failed_or_cancelled_take_is_no_longer_under_way() {
    let mut stt = engine(&[]).failing_short();
    let mut recovery = ShortRecovery::new(ShortWord::Answer(JarvisVoice::Finished));
    let audio = take(300);
    recovery.push(&audio, audio.len() as u64);
    recovery.start(&mut stt, 0..position(700), Lang::Fr);
    assert!(recovery.step(&mut stt, Lang::Fr).is_err());
    assert!(!recovery.under_way());
    let mut stt = engine(&["oui"]).holding_short(5);
    recovery.start(&mut stt, 0..position(700), Lang::Fr);
    recovery.cancel(&mut stt);
    assert!(!recovery.under_way());
    // The engine dropped it too: a step gives nothing.
    assert_eq!(stt.step_short().unwrap(), crate::stt::ShortStep::Done(None));
}

#[test]
fn a_take_is_read_with_the_voice_it_started_with() {
    // Started while Jarvis spoke, which would refuse « oui »; the voice
    // finished before the take was read, which counts.
    let mut stt = engine(&["Oui."]).holding_short(1);
    let mut recovery = ShortRecovery::new(ShortWord::Answer(JarvisVoice::Speaking));
    let audio = take(300);
    recovery.push(&audio, audio.len() as u64);
    recovery.start(&mut stt, 0..position(700), Lang::Fr);
    recovery.set_word(ShortWord::Answer(JarvisVoice::Finished));
    assert_eq!(recovery.step(&mut stt, Lang::Fr).unwrap(), None);
    assert_eq!(
        recovery.step(&mut stt, Lang::Fr).unwrap(),
        Some(Recovered {
            word: "oui",
            speech_end: position(700),
        })
    );
}

#[test]
fn clearing_the_take_drops_the_audio_kept() {
    let mut short = ShortTake::default();
    short.push(&take(300), position(700));
    assert!(short.word(0..position(700)).is_some());
    short.clear();
    assert!(short.word(0..position(700)).is_none());
}

#[test]
fn a_speech_range_past_the_kept_audio_stops_at_the_take_s_end() {
    let mut short = ShortTake::default();
    short.push(&take(300), position(700));
    // The detector's end reaches far past what the take kept.
    let word = short.word(0..position(3_000)).expect("the loud part");
    assert_eq!(word.len(), 500 * MS);
}

/// What a take of the name heard as `heard` gives at rest.
fn name_from(heard: &str) -> Option<Recovered> {
    let mut stt = engine(&[heard]);
    let mut recovery = ShortRecovery::new(ShortWord::Name);
    let audio = take(300);
    recovery.push(&audio, audio.len() as u64);
    recovery.start(&mut stt, 0..position(700), Lang::Fr);
    recovery.step(&mut stt, Lang::Fr).unwrap()
}

#[test]
fn at_rest_a_take_whose_copy_reads_as_a_call_gives_the_name() {
    // Each copy of the take is read alone: one heard right is enough.
    for heard in [
        "Jarvis, Jarvis",
        "Service, Jarvis",
        "Jarvi. Jarvi",
        "Janvis, Jarvis",
    ] {
        assert_eq!(
            name_from(heard),
            Some(Recovered {
                word: "Jarvis",
                speech_end: position(700),
            }),
            "{heard}"
        );
    }
}

#[test]
fn at_rest_a_take_of_another_word_or_an_answer_gives_nothing() {
    for heard in [
        "Charles, Charles",
        "Service, service",
        "J'arrive, j'arrive",
        "oui",
        "stop",
        "Travis, travis",
        "Garvis, garvis",
        "Sharvis, charvis",
        "Chavez, chavez",
        "Parvis, parvis",
        "Pavice, pavise",
    ] {
        assert_eq!(name_from(heard), None, "{heard}");
    }
}
