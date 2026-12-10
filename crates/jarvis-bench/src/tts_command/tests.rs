//! Tests of the `tts` command's arguments: a voice names its language, each
//! engine takes the voices it can speak, and a run that would measure nothing
//! is refused.

use clap::Parser;
use jarvis_protocol::Lang;

use super::{kyutai_settings, parse_voice, sherpa_settings};
use crate::{Cli, Command};

#[test]
fn a_voice_names_its_language() {
    assert_eq!(
        parse_voice("fr=voices/estelle.wav"),
        Ok((Lang::Fr, "voices/estelle.wav".to_owned()))
    );
    assert_eq!(parse_voice("en=3"), Ok((Lang::En, "3".to_owned())));
    assert!(parse_voice("de=3").is_err());
    assert!(parse_voice("voices/estelle.wav").is_err());
}

#[test]
fn supertonic_voices_are_speaker_ids() {
    let cli = Cli::try_parse_from([
        "jarvis-bench",
        "tts",
        "--answers",
        "a.jsonl",
        "--out",
        "out",
        "--engine",
        "supertonic",
        "--model",
        "models/supertonic",
        "--voice",
        "fr=x",
    ])
    .unwrap();
    let Command::Tts(args) = cli.command else {
        panic!("tts command");
    };
    assert!(sherpa_settings(&args).is_err(), "« x » is no speaker id");
}

#[test]
fn a_kokoro_voice_speaks_english_and_only_it_takes_lexicons() {
    let parse = |extra: &[&str]| {
        let mut args = vec![
            "jarvis-bench",
            "tts",
            "--answers",
            "a.jsonl",
            "--out",
            "out",
            "--model",
            "models/kokoro",
        ];
        args.extend_from_slice(extra);
        let Command::Tts(args) = Cli::try_parse_from(args).unwrap().command else {
            panic!("tts command");
        };
        sherpa_settings(&args)
    };
    let english = parse(&[
        "--engine",
        "kokoro",
        "--voice",
        "en=3",
        "--lexicon",
        "x.txt",
    ])
    .unwrap()
    .unwrap();
    assert_eq!(
        english.model,
        jarvis_bench::tts::sherpa::Model::Kokoro {
            speaker: 3,
            extra_lexicons: vec![std::path::PathBuf::from("x.txt")],
        }
    );
    assert!(parse(&["--engine", "kokoro", "--voice", "fr=3"]).is_err());
    assert!(parse(&["--engine", "kokoro", "--voice", "en=x"]).is_err());
    assert!(
        parse(&["--engine", "vits", "--voice", "en=0", "--lexicon", "x.txt"]).is_err(),
        "a lexicon for another voice would be ignored"
    );
    assert!(
        parse(&["--lexicon", "x.txt"]).is_err(),
        "nor the fake voice"
    );
}

#[test]
fn kyutai_pocket_takes_voice_folders_and_only_it_a_precision() {
    let parse = |extra: &[&str]| {
        let mut args = vec![
            "jarvis-bench",
            "tts",
            "--answers",
            "a.jsonl",
            "--out",
            "out",
        ];
        args.extend_from_slice(extra);
        let Command::Tts(args) = Cli::try_parse_from(args).unwrap().command else {
            panic!("tts command");
        };
        args
    };
    let args = parse(&[
        "--engine",
        "kyutai-pocket",
        "--voice",
        "fr=models/pocket-tts-fr-estelle",
        "--precision",
        "f32",
    ]);
    let settings = kyutai_settings(&args).unwrap().unwrap();
    assert_eq!(
        settings.voices,
        [(Lang::Fr, "models/pocket-tts-fr-estelle".into())]
    );
    assert_eq!(
        settings.precision,
        jarvis_bench::tts::kyutai::Precision::F32
    );
    assert!(sherpa_settings(&args).unwrap().is_none());
    assert!(kyutai_settings(&parse(&["--engine", "kyutai-pocket"])).is_err());
    assert!(sherpa_settings(&parse(&["--precision", "int8"])).is_err());
}

/// A run that would measure nothing, or report a niceness Linux does
/// not apply (it stops at 19), is refused.
#[test]
fn repeat_and_load_niceness_are_bounded() {
    let parse = |extra: &[&str]| {
        let mut args = vec![
            "jarvis-bench",
            "tts",
            "--answers",
            "a.jsonl",
            "--out",
            "out",
        ];
        args.extend_from_slice(extra);
        Cli::try_parse_from(args)
    };
    assert!(parse(&["--repeat", "0"]).is_err());
    assert!(parse(&["--repeat", "1"]).is_ok());
    assert!(parse(&["--load-cpu", "4", "--load-nice", "20"]).is_err());
    assert!(parse(&["--load-cpu", "4", "--load-nice", "19"]).is_ok());
    assert!(parse(&["--load-nice", "10"]).is_err(), "no load to nice");
}
