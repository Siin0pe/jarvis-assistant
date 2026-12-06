//! Short words said alone, « oui », « non », « stop », recovered on
//! Nemotron when the stream gives them no text, and short noises ignored
//! (JAR-98).
//!
//! Ignored by default, as `stt_model.rs`: the model is too large for CI. They
//! run on the bench machine with the model of `models.lock` and a folder of
//! 16 kHz mono WAV files, each named after what it says, its last word
//! before `.wav`: `<voice>-oui.wav`, `<voice>-stop.wav`, `noise-<what>.wav`.
//! A name holding `-en-` is an English speaker's, heard as the user's
//! language English; any other, French.
//!
//! ```text
//! JARVIS_TEST_STT_MODEL=<models>/nemotron-3.5-asr-streaming-1120ms-int8 \
//! JARVIS_TEST_SHORT_WORDS=<folder of clips> \
//!     cargo nextest run -p jarvis-voice --run-ignored only -E 'binary(short_words_model)'
//! ```
//!
//! The human's recordings of 6 December 2026 replay the same way: name them
//! `<speaker>-<n>-stop.wav` and so on.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use jarvis_protocol::Lang;
use jarvis_voice::{
    JarvisVoice, SAMPLE_RATE, ShortAnswer, ShortTake, StreamingTransducer, SttEngine,
    SystemPriority,
};

#[path = "support/audio.rs"]
mod audio;

/// 20 ms, as the microphone gives them.
const FRAME: usize = SAMPLE_RATE as usize / 50;

/// Silence fed after a clip: the speech detector ends speech after 500 ms
/// of it (ADR-0033), and the listening loop recovers the take then.
const END_SILENCE: Duration = Duration::from_millis(500);

fn env_dir(name: &str) -> PathBuf {
    std::env::var_os(name).map_or_else(|| panic!("set {name}"), PathBuf::from)
}

/// What a clip says, from its name: `None` for a noise.
fn expected(path: &Path) -> Option<ShortAnswer> {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    if stem.starts_with("noise") {
        return None;
    }
    let word = stem.rsplit('-').next().unwrap_or_default();
    let word = word.trim_end_matches(|c: char| c.is_ascii_digit());
    Some(match word {
        "oui" | "ouais" | "yes" | "yeah" => ShortAnswer::Yes,
        "non" | "nan" | "no" | "nope" => ShortAnswer::No,
        "stop" => ShortAnswer::Stop,
        other => panic!("{} says an unknown word: {other}", path.display()),
    })
}

/// The language of the clip's speaker, the user's language setting.
fn speaker_lang(path: &Path) -> Lang {
    let name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    if name.contains("-en-") {
        Lang::En
    } else {
        Lang::Fr
    }
}

/// What one clip gave.
#[derive(Debug)]
struct Outcome {
    /// The stream's text for the take, if any.
    stream: Option<String>,
    /// The answer recovered from the take alone, when the stream gave none.
    recovered: Option<ShortAnswer>,
    /// The time the recovery took.
    took: Duration,
}

impl Outcome {
    /// The answer the listening loop acts on: the stream's text read as a
    /// short answer, else the recovered one.
    fn answer(&self, lang: Lang) -> Option<ShortAnswer> {
        self.stream
            .as_deref()
            .and_then(|text| ShortAnswer::read(text, lang))
            .or(self.recovered)
    }
}

#[allow(clippy::unwrap_used, reason = "test helper")]
fn listen(
    engine: &mut StreamingTransducer,
    clip: &[f32],
    voice: JarvisVoice,
    lang: Lang,
) -> Outcome {
    engine.reset();
    let mut take = ShortTake::new();
    let mut texts = Vec::new();
    let silence = vec![0.0; FRAME];
    let end = END_SILENCE.as_millis() / 20;
    let frames = clip
        .chunks(FRAME)
        .chain((0..end).map(|_| silence.as_slice()));
    // Every frame is kept, as the endpointer keeps every block: the clip is
    // the speech, the silence after it the detector's wait.
    let mut position = 0;
    for frame in frames {
        let transcripts = engine.accept(frame).unwrap();
        texts.extend(transcripts.into_iter().map(|t| t.text));
        position += frame.len() as u64;
        take.push(frame, position);
    }
    let speech = 0..clip.len() as u64;
    let started = Instant::now();
    // Only when the stream gave no text, as the endpointer does.
    let recovered = if texts.is_empty() {
        take.recover(engine, voice, lang, speech).unwrap()
    } else {
        None
    };
    Outcome {
        stream: texts.pop(),
        recovered,
        took: started.elapsed(),
    }
}

#[allow(clippy::unwrap_used, reason = "test")]
fn clips() -> Vec<(PathBuf, Vec<f32>)> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(env_dir("JARVIS_TEST_SHORT_WORDS"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "wav"))
        .collect();
    paths.sort();
    paths
        .into_iter()
        .map(|path| {
            let samples = audio::recording(&path);
            (path, samples)
        })
        .collect()
}

#[allow(clippy::unwrap_used, reason = "test")]
fn transducer() -> StreamingTransducer {
    let dir = env_dir("JARVIS_TEST_STT_MODEL");
    StreamingTransducer::load(dir.parent().unwrap(), &SystemPriority).unwrap()
}

/// Every clip is replayed: a clip read as another answer, or a noise read
/// as one, fails the test; a word heard as nothing is only counted, since
/// synthetic voices say some words badly (the Coqui CSS10 voice's lone
/// words are mostly unheard, by the stream too). Each answer must be
/// recognized at least once.
#[test]
#[ignore = "needs the speech recognition model and the clips"]
fn short_words_alone_are_recognized_and_short_noises_ignored() {
    let mut engine = transducer();
    let (mut wrong, mut missed) = (Vec::new(), Vec::new());
    let mut recognized = Vec::new();
    let (mut words, mut from_stream, mut recovered) = (0, 0, 0);
    let mut times = Vec::new();
    for (path, clip) in clips() {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let want = expected(&path);
        let lang = speaker_lang(&path);
        let outcome = listen(&mut engine, &clip, JarvisVoice::Finished, lang);
        println!(
            "{name:32} stream {:20} recovered {:12} in {:>5} ms",
            format!("{:?}", outcome.stream),
            format!("{:?}", outcome.recovered),
            outcome.took.as_millis()
        );
        if outcome.stream.is_none() {
            times.push(outcome.took);
        }
        if want.is_some() {
            words += 1;
            from_stream += usize::from(outcome.stream.is_some());
            recovered += usize::from(outcome.stream.is_none() && outcome.recovered == want);
        }
        match outcome.answer(lang) {
            got if got == want => recognized.extend(got),
            None => missed.push(name),
            got => wrong.push(format!("{name}: {got:?} for {want:?}")),
        }
    }
    times.sort();
    println!(
        "{words} words: {from_stream} with text from the stream, {recovered} recovered, \
         {} missed {missed:?}; recovery time median {:?}, max {:?}",
        missed.len(),
        times.get(times.len() / 2),
        times.last()
    );
    assert_eq!(wrong, Vec::<String>::new());
    for answer in [ShortAnswer::Yes, ShortAnswer::No, ShortAnswer::Stop] {
        assert!(recognized.contains(&answer), "{answer:?} never recognized");
    }
}

#[test]
#[ignore = "needs the speech recognition model and the clips"]
fn while_jarvis_speaks_only_stop_is_recovered() {
    let mut engine = transducer();
    let mut stops = 0;
    for (path, clip) in clips() {
        let outcome = listen(
            &mut engine,
            &clip,
            JarvisVoice::Speaking,
            speaker_lang(&path),
        );
        let recovered = outcome.recovered;
        assert!(
            recovered.is_none() || recovered == Some(ShortAnswer::Stop),
            "{}: {recovered:?}",
            path.display()
        );
        stops += usize::from(recovered == Some(ShortAnswer::Stop));
    }
    // « stop » is still recovered while Jarvis speaks, not only the others
    // refused.
    assert!(stops > 0, "no « stop » recovered while Jarvis speaks");
}
