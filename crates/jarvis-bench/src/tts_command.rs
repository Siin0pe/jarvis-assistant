//! The `tts` command: speaks answers through the voice's sentence queue
//! and writes a report (JAR-86).

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::Context as _;
use clap::ValueEnum;
use jarvis_bench::load::{BackgroundLoad, Load};
use jarvis_bench::machine::Machine;
use jarvis_bench::metrics::resources::ResourceMonitor;
use jarvis_bench::replay::EngineInfo;
use jarvis_bench::tts::fake::FakeVoice;
use jarvis_bench::tts::kyutai::{KyutaiSettings, KyutaiTts, Precision};
use jarvis_bench::tts::report::{LangSummary, TtsReport};
use jarvis_bench::tts::sherpa::{Model, SherpaSettings, SherpaTts};
use jarvis_bench::tts::{answers, measure};
use jarvis_bench::wav;
use jarvis_protocol::Lang;
use jarvis_voice::{SpeakerSettings, Speech, TtsEngine};

#[derive(Debug, clap::Args)]
pub(crate) struct TtsArgs {
    /// Answers to speak: one JSON object per line (`lang`, `sentences`).
    #[arg(long)]
    pub(crate) answers: PathBuf,
    /// Folder of the reports.
    #[arg(long)]
    pub(crate) out: PathBuf,
    /// Folder for the speech of each answer, as WAV files to listen to.
    #[arg(long)]
    pub(crate) wav_out: Option<PathBuf>,
    /// Voice under test.
    #[arg(long, value_enum, default_value_t = Voice::Fake)]
    pub(crate) engine: Voice,
    /// Model folder (a sherpa-onnx voice).
    #[arg(long, required_if_eq_any([("engine", "pocket"), ("engine", "supertonic"), ("engine", "vits"), ("engine", "kokoro")]))]
    pub(crate) model: Option<PathBuf>,
    /// Voice of a language: `en=<reference wav>` for Pocket TTS,
    /// `fr=<speaker id>` for Supertonic, VITS and Kokoro (one language for
    /// VITS, English for Kokoro), `fr=<voice folder>` for Kyutai's Pocket
    /// TTS (model, tokenizer and voice state, as `models.lock` installs it).
    #[arg(long, value_parser = parse_voice)]
    pub(crate) voice: Vec<(Lang, String)>,
    /// A lexicon read after the model's own, for the words it lacks
    /// (Kokoro): repeat for several.
    #[arg(long)]
    pub(crate) lexicon: Vec<PathBuf>,
    /// Seconds of the reference recording used (Pocket TTS).
    #[arg(long, default_value_t = 10.0)]
    pub(crate) reference_seconds: f32,
    /// Inference threads.
    #[arg(long, default_value_t = 2)]
    pub(crate) threads: u32,
    /// Weights of Kyutai's Pocket TTS: `auto` is int8 where the build and
    /// the processor have AVX2 and FMA, f32 otherwise (ADR-0042, JAR-179).
    #[arg(long, value_enum, default_value_t = PrecisionArg::Auto)]
    pub(crate) precision: PrecisionArg,
    /// Sampler steps (a sherpa-onnx voice).
    #[arg(long, default_value_t = 5)]
    pub(crate) steps: u32,
    /// The queue's `min_sentence_chars`.
    #[arg(long, default_value_t = 0)]
    pub(crate) min_sentence_chars: usize,
    /// Speaks each answer this many times.
    #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u16).range(1..))]
    pub(crate) repeat: u16,
    /// Runs `stress-ng --cpu <N>` during the measure, then stops it.
    #[arg(long, value_name = "N")]
    pub(crate) load_cpu: Option<u32>,
    /// Niceness of that load: 10 has it yield to the bench, as Jarvis's
    /// voice threads would run above other programs (Unix only).
    #[arg(long, default_value_t = 0, requires = "load_cpu",
          value_parser = clap::value_parser!(u32).range(0..=19))]
    pub(crate) load_nice: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum Voice {
    /// 50 ms + 2 ms per character, 60 ms of silence per character: checks
    /// the bench, not a model.
    Fake,
    /// Kyutai's Pocket TTS through sherpa-onnx.
    Pocket,
    /// Supertone's Supertonic 3 through sherpa-onnx.
    Supertonic,
    /// A VITS voice without espeak-ng (characters or a lexicon) through
    /// sherpa-onnx: one language.
    Vits,
    /// A Kokoro voice reading Misaki's English lexicon through sherpa-onnx.
    Kokoro,
    /// Kyutai's Pocket TTS through Kyutai's own model code (vendored,
    /// ADR-0042), with its predefined voices.
    KyutaiPocket,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum PrecisionArg {
    /// int8 where the build and the processor have AVX2 and FMA, f32
    /// otherwise.
    Auto,
    F32,
    Int8,
}

/// Parses `fr=<voice>`.
pub(crate) fn parse_voice(text: &str) -> Result<(Lang, String), String> {
    let (lang, path) = text
        .split_once('=')
        .ok_or_else(|| format!("expected <lang>=<wav>, got {text}"))?;
    Ok((jarvis_bench::tts::parse_lang(lang)?, path.to_owned()))
}

pub(crate) fn tts(args: &TtsArgs) -> anyhow::Result<()> {
    let once = answers::load(&args.answers)
        .with_context(|| format!("answers {}", args.answers.display()))?;
    let answers: Vec<_> = (0..args.repeat)
        .flat_map(|_| once.iter().cloned())
        .collect();
    std::fs::create_dir_all(&args.out)
        .with_context(|| format!("reports folder {}", args.out.display()))?;
    if let Some(dir) = &args.wav_out {
        std::fs::create_dir_all(dir).with_context(|| format!("WAV folder {}", dir.display()))?;
    }
    let sherpa = sherpa_settings(args)?;

    let background = args
        .load_cpu
        .map(|workers| BackgroundLoad::stress_ng_niced(workers, args.load_nice))
        .transpose()?;
    let load = background.as_ref().map_or(Load::Idle, |b| b.load().clone());
    let machine = Machine::current();
    let date = jiff::Timestamp::now()
        .round(jiff::Unit::Second)?
        .to_string();
    tracing::info!(answers = answers.len(), ?load, "measuring");

    // Started before the engine, so its model's memory is counted.
    let monitor = ResourceMonitor::start(Duration::from_millis(500))?;
    let loading = Instant::now();
    let engine = load_voice(args, sherpa.as_ref());
    let load_seconds = loading.elapsed().as_secs_f64();
    let settings = SpeakerSettings {
        min_sentence_chars: args.min_sentence_chars,
    };
    let mut langs: Vec<Lang> = answers.iter().map(|a| a.lang).collect();
    langs.sort_unstable();
    langs.dedup();
    // The first round only is kept to listen to: the others say the same.
    let keep_speech_of = if args.wav_out.is_some() {
        once.len()
    } else {
        0
    };
    let spoken = engine.and_then(|(engine, info)| {
        speak(engine, &langs, &answers, &settings, keep_speech_of)
            .map(|(spoken, warm_up_seconds)| (spoken, info, warm_up_seconds))
    });
    let resources = monitor.stop();
    let stopped = background.map(BackgroundLoad::stop).transpose();
    let (spoken, engine, warm_up_seconds) = match spoken {
        Ok(spoken) => spoken,
        Err(error) => {
            if let Err(other) = &resources {
                tracing::warn!(error = %other, "resource monitor");
            }
            if let Err(other) = &stopped {
                tracing::warn!(error = %other, "background load");
            }
            return Err(error);
        }
    };
    let resources = resources?;
    stopped?;

    let (results, speeches): (Vec<_>, Vec<_>) =
        spoken.into_iter().map(|s| (s.result, s.speech)).unzip();
    let report = TtsReport {
        date,
        voices: args
            .voice
            .iter()
            .map(|(lang, voice)| {
                let name = Path::new(voice)
                    .file_name()
                    .map_or_else(|| voice.clone(), |n| n.to_string_lossy().into_owned());
                (*lang, name)
            })
            .collect(),
        engine,
        machine,
        load,
        min_sentence_chars: args.min_sentence_chars,
        resources,
        load_seconds,
        warm_up_seconds,
        langs: [Lang::Fr, Lang::En]
            .into_iter()
            .filter_map(|lang| LangSummary::of(lang, &results))
            .collect(),
        answers: results,
    };
    if let Some(dir) = &args.wav_out {
        write_wavs(dir, &report, &speeches)?;
    }
    let (json, markdown) = report.write(&args.out)?;
    tracing::info!(json = %json.display(), markdown = %markdown.display(), "report written");
    Ok(())
}

/// Warms `engine` up in `langs`, then speaks `answers`: their measures and
/// the warm-up's time, in seconds. The system's clock: the bench measures a
/// real voice (JAR-129).
fn speak(
    mut engine: Box<dyn TtsEngine>,
    langs: &[Lang],
    answers: &[answers::Answer],
    settings: &SpeakerSettings,
    keep_speech_of: usize,
) -> anyhow::Result<(Vec<measure::Spoken>, f64)> {
    let clock: std::sync::Arc<dyn jarvis_voice::clock::Clock> =
        std::sync::Arc::new(jarvis_voice::clock::SystemClock::start());
    let warm_up = measure::warm_up(engine.as_mut(), langs, clock.as_ref())?;
    let spoken = measure::speak_all(
        engine,
        answers,
        settings,
        Duration::from_secs(120),
        keep_speech_of,
        &clock,
    )?;
    Ok((spoken, warm_up.as_secs_f64()))
}

/// Loads the voice the arguments ask for.
fn load_voice(
    args: &TtsArgs,
    sherpa: Option<&SherpaSettings>,
) -> anyhow::Result<(Box<dyn TtsEngine>, EngineInfo)> {
    if let Some(settings) = kyutai_settings(args)? {
        let tts = KyutaiTts::load(&settings)?;
        return Ok((Box::new(tts), KyutaiTts::info(&settings)));
    }
    // `sherpa_settings` gives settings for every other engine but the fake
    // one.
    match sherpa {
        None => Ok((
            Box::new(FakeVoice::new(
                Duration::from_millis(50),
                Duration::from_millis(2),
                Duration::from_millis(60),
            )),
            EngineInfo {
                name: "fake".to_owned(),
                model: "fake".to_owned(),
                version: env!("CARGO_PKG_VERSION").to_owned(),
                threads: args.threads,
            },
        )),
        Some(settings) => SherpaTts::load(settings)
            .map(|tts| {
                (
                    Box::new(tts) as Box<dyn TtsEngine>,
                    SherpaTts::info(settings),
                )
            })
            .map_err(Into::into),
    }
}

/// Writes the speech of each answer to `dir`, to listen to, named after
/// the report so that no run overwrites another's.
fn write_wavs(dir: &Path, report: &TtsReport, speeches: &[Option<Speech>]) -> anyhow::Result<()> {
    let stem = report.stem();
    let kept = speeches.iter().map_while(Option::as_ref);
    for (index, (answer, speech)) in report.answers.iter().zip(kept).enumerate() {
        let lang = jarvis_bench::metrics::normalize::Lang::from(answer.lang).code();
        let path = dir.join(format!("{stem}-{index:02}-{lang}.wav"));
        wav::write_at(&path, &speech.samples, speech.sample_rate)?;
    }
    Ok(())
}

/// A speaker id given on the command line.
fn speaker_id(sid: &str) -> anyhow::Result<u32> {
    sid.parse().with_context(|| format!("speaker id {sid}"))
}

/// The sherpa-onnx voice the arguments ask for, if any.
pub(crate) fn sherpa_settings(args: &TtsArgs) -> anyhow::Result<Option<SherpaSettings>> {
    if !args.lexicon.is_empty() && args.engine != Voice::Kokoro {
        anyhow::bail!("--lexicon is for a Kokoro voice");
    }
    if args.precision != PrecisionArg::Auto && args.engine != Voice::KyutaiPocket {
        anyhow::bail!("--precision is for Kyutai's Pocket TTS");
    }
    let model = match args.engine {
        Voice::Fake | Voice::KyutaiPocket => return Ok(None),
        Voice::Pocket => Model::Pocket {
            voices: args
                .voice
                .iter()
                .map(|(lang, wav)| (*lang, PathBuf::from(wav)))
                .collect(),
            reference_seconds: args.reference_seconds,
        },
        Voice::Supertonic => Model::Supertonic {
            voices: args
                .voice
                .iter()
                .map(|(lang, sid)| speaker_id(sid).map(|sid| (*lang, sid)))
                .collect::<anyhow::Result<_>>()?,
        },
        Voice::Vits => {
            let [(lang, sid)] = args.voice.as_slice() else {
                anyhow::bail!("a VITS voice speaks one language: give one --voice");
            };
            Model::Vits {
                voice: (*lang, speaker_id(sid)?),
            }
        }
        Voice::Kokoro => {
            let [(Lang::En, sid)] = args.voice.as_slice() else {
                anyhow::bail!("a Kokoro voice speaks English only: give one --voice en=<id>");
            };
            Model::Kokoro {
                speaker: speaker_id(sid)?,
                extra_lexicons: args.lexicon.clone(),
            }
        }
    };
    let model_dir = args.model.clone().context("--model is required")?;
    Ok(Some(SherpaSettings {
        model_dir,
        model,
        threads: args.threads,
        steps: args.steps,
    }))
}

/// Kyutai's Pocket TTS voices the arguments ask for, if that is the engine.
pub(crate) fn kyutai_settings(args: &TtsArgs) -> anyhow::Result<Option<KyutaiSettings>> {
    if args.engine != Voice::KyutaiPocket {
        return Ok(None);
    }
    if args.voice.is_empty() {
        anyhow::bail!("give a voice folder per language: --voice fr=<folder>");
    }
    Ok(Some(KyutaiSettings {
        voices: args
            .voice
            .iter()
            .map(|(lang, dir)| (*lang, PathBuf::from(dir)))
            .collect(),
        precision: match args.precision {
            PrecisionArg::Auto => Precision::for_this_machine(),
            PrecisionArg::F32 => Precision::F32,
            PrecisionArg::Int8 => Precision::Int8,
        },
        threads: usize::try_from(args.threads)?,
    }))
}

#[cfg(test)]
mod tests;
