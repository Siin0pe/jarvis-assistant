//! Tests of the `tts` command's arguments: a voice names its language, each
//! engine takes the voices it can speak, and a run that would measure nothing
//! is refused.

use clap::Parser;
use jarvis_protocol::Lang;

use super::{kyutai_settings, parse_voice};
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
    assert!(kyutai_settings(&parse(&["--engine", "kyutai-pocket"])).is_err());
    assert!(kyutai_settings(&parse(&["--precision", "int8"])).is_err());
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
