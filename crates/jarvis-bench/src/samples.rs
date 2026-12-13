//! Voice samples: the voice test's sentence ([`voice_sample`]) spoken with
//! each voice of `models.lock`, through the voice engine Jarvis speaks
//! with, one WAV file per voice named `<id>.wav`. The release encodes them
//! into the samples the HUD plays while a voice is not downloaded
//! (`.github/workflows/voice-samples.yml`), with [`NOTICE_FILE`], the
//! license of each voice.
//!
//! ```text
//! jarvis-models fetch --dest <models> $(jarvis-bench samples --list)
//! jarvis-bench samples --models <models> --out <folder>
//! ```

use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, bail};
use jarvis_models::Manifest;
use jarvis_protocol::voice_sample;
use jarvis_voice::{CatalogVoice, SherpaSettings, TtsEngine, VoiceCatalog, Voices};

use crate::wav;

/// The arguments of `jarvis-bench samples`.
#[derive(Debug, clap::Args)]
pub struct SamplesArgs {
    /// Prints the id of each voice, one per line, and speaks nothing: the
    /// models to fetch first.
    #[arg(long, conflicts_with_all = ["models", "out"])]
    pub list: bool,
    /// The models' folder, as `jarvis-models fetch --dest` fills it: each
    /// voice in `<models>/<id>/`.
    #[arg(long, required_unless_present = "list")]
    pub models: Option<PathBuf>,
    /// Folder of the samples: one `<id>.wav` per voice.
    #[arg(long, required_unless_present = "list")]
    pub out: Option<PathBuf>,
    /// Inference threads of each voice.
    #[arg(long, default_value_t = 2)]
    pub threads: u32,
}

/// Speaks the sample of every voice of the manifest built into the binary,
/// or lists the voices with `--list`.
///
/// # Errors
///
/// When the manifest lists no voice, a voice cannot load or speak, or a
/// file cannot be written: a release never ships without a voice's sample.
pub fn run(args: &SamplesArgs) -> anyhow::Result<()> {
    let manifest = Manifest::bundled().context("models.lock")?;
    let (models, out) = match (&args.models, &args.out) {
        (Some(models), Some(out)) if !args.list => (models.as_path(), out.as_path()),
        _ => return list(&manifest),
    };
    let voices = catalog_voices(&manifest, models);
    if voices.is_empty() {
        bail!("models.lock lists no voice");
    }
    std::fs::create_dir_all(out).with_context(|| format!("samples folder {}", out.display()))?;
    let settings = SherpaSettings {
        threads: args.threads,
    };
    speak_each(&voices, out, |voice| load(voice, &settings))?;
    let path = out.join(NOTICE_FILE);
    std::fs::write(&path, notice(&manifest))
        .with_context(|| format!("notice {}", path.display()))?;
    Ok(())
}

/// The file beside the samples that names, for each one, the voice that
/// speaks it and that voice's license: the attribution goes with the files.
pub const NOTICE_FILE: &str = "NOTICE.txt";

/// The text of [`NOTICE_FILE`]: each voice's sample, its name, its license
/// and where its model comes from, as `models.lock` gives them.
#[must_use]
pub fn notice(manifest: &Manifest) -> String {
    let voices = manifest.voices().map(|(model, voice)| {
        format!(
            "\n{id}.ogg: {name}\n  License: {license}\n  Source: {homepage}\n",
            id = model.id,
            name = voice.name,
            license = model.license,
            homepage = model.homepage,
        )
    });
    std::iter::once(String::from(
        "Speech synthesized by Jarvis with the voices below; no recording of a person.\n",
    ))
    .chain(voices)
    .collect()
}

/// Prints the id of each voice of `manifest`, one per line.
fn list(manifest: &Manifest) -> anyhow::Result<()> {
    let mut stdout = std::io::stdout().lock();
    for (model, _) in manifest.voices() {
        writeln!(stdout, "{}", model.id)?;
    }
    Ok(())
}

/// The voices of `manifest`, in its order, each in its folder under
/// `models`.
#[must_use]
pub fn catalog_voices(manifest: &Manifest, models: &Path) -> Vec<CatalogVoice> {
    manifest
        .voices()
        .map(|(model, voice)| CatalogVoice {
            id: model.id.clone(),
            lang: voice.lang,
            engine: voice.engine,
            speaker: voice.speaker,
            dir: model.dir_in(models),
        })
        .collect()
}

/// Speaks the voice test's sentence in each voice's language with the
/// engine `load` gives for it, into `<out>/<id>.wav`, at the voice's own
/// rate. Gives the files written, in the voices' order.
///
/// # Errors
///
/// When a voice cannot load, cannot speak, or gives no sound, naming the
/// voice; or when a file cannot be written.
pub fn speak_each(
    voices: &[CatalogVoice],
    out: &Path,
    mut load: impl FnMut(&CatalogVoice) -> anyhow::Result<Box<dyn TtsEngine>>,
) -> anyhow::Result<Vec<PathBuf>> {
    let mut written = Vec::with_capacity(voices.len());
    for voice in voices {
        let mut engine = load(voice).with_context(|| format!("voice {} cannot load", voice.id))?;
        let speech = engine
            .synthesize(voice_sample(voice.lang), voice.lang)
            .with_context(|| format!("voice {} cannot speak its sample", voice.id))?;
        if speech.samples.is_empty() {
            bail!("voice {} gave no sound for its sample", voice.id);
        }
        let path = out.join(format!("{}.wav", voice.id));
        wav::write_at(&path, &speech.samples, speech.sample_rate)
            .with_context(|| format!("sample {}", path.display()))?;
        tracing::info!(voice = %voice.id, path = %path.display(), "sample written");
        written.push(path);
    }
    Ok(written)
}

/// Loads `voice` alone, as Jarvis loads it, warm-up included.
fn load(voice: &CatalogVoice, settings: &SherpaSettings) -> anyhow::Result<Box<dyn TtsEngine>> {
    let choice = BTreeMap::from([(voice.lang, voice.id.clone())]);
    let started = Voices::start(VoiceCatalog::new(vec![voice.clone()]), settings, &choice)?;
    if let Some(error) = started.unavailable.into_values().next() {
        return Err(error.into());
    }
    Ok(Box::new(started.voices))
}

#[cfg(test)]
mod tests;
