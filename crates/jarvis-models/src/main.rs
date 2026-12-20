//! `jarvis-models`: the development tool that downloads the models of
//! `models.lock` and checks them.
//!
//! ```text
//! jarvis-models list  [--manifest <file>]
//! jarvis-models fetch [--manifest <file>] [--dest <folder>] [<id>…]
//! ```
//!
//! `fetch` installs every model but the language models and their vision
//! projectors (tens of gigabytes: name the ones wanted), or the ones named,
//! into `--dest`, by default `<data>/models/` (`JARVIS_DATA_DIR` moves the data folder). It
//! goes on after a model fails and exits with an error if any did. Without
//! `--manifest`, it reads the manifest built into the binary.

#![forbid(unsafe_code)]
use std::io::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{Context as _, bail};
use jarvis_models::{Installer, Manifest, Model, Outcome};
use jarvis_protocol::ModelPart;
use lexopt::prelude::*;

/// Same data-folder lookup as `jarvis-storage::DataDir::resolve` (`JARVIS_DATA_DIR`,
/// else `Jarvis` in the local application data folder), avoiding a crate edge
/// from `jarvis-models` to `jarvis-storage`.
fn default_models_dir() -> anyhow::Result<PathBuf> {
    let root = match std::env::var_os("JARVIS_DATA_DIR") {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => dirs::data_local_dir()
            .context("no data folder: pass --dest")?
            .join("Jarvis"),
    };
    Ok(root.join("models"))
}

const USAGE: &str = "usage:
  jarvis-models list  [--manifest <file>]
  jarvis-models fetch [--manifest <file>] [--dest <folder>] [<id>...]";

#[derive(Debug)]
enum Action {
    List,
    Fetch {
        dest: Option<PathBuf>,
        ids: Vec<String>,
    },
}

#[derive(Debug)]
struct Args {
    action: Action,
    manifest: Option<PathBuf>,
}

fn parse_args() -> anyhow::Result<Args> {
    let mut parser = lexopt::Parser::from_env();
    let action = match parser.next()? {
        Some(Value(word)) if word == "list" => Action::List,
        Some(Value(word)) if word == "fetch" => Action::Fetch {
            dest: None,
            ids: Vec::new(),
        },
        _ => bail!("{USAGE}"),
    };
    let mut args = Args {
        action,
        manifest: None,
    };
    while let Some(arg) = parser.next()? {
        match (arg, &mut args.action) {
            (Long("manifest"), _) => args.manifest = Some(parser.value()?.into()),
            (Long("dest"), Action::Fetch { dest, .. }) => *dest = Some(parser.value()?.into()),
            (Value(id), Action::Fetch { ids, .. }) => ids.push(id.string()?),
            (arg, _) => bail!("{}\n{USAGE}", arg.unexpected()),
        }
    }
    Ok(args)
}

#[tokio::main]
async fn main() -> anyhow::Result<ExitCode> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::builder()
                .with_default_directive(tracing::Level::INFO.into())
                .from_env()?,
        )
        .with_writer(std::io::stderr)
        .init();

    let args = parse_args()?;
    let manifest = match &args.manifest {
        Some(path) => Manifest::load(path)?,
        None => Manifest::bundled()?,
    };
    match args.action {
        Action::List => list(&manifest),
        Action::Fetch { dest, ids } => fetch(&manifest, dest, &ids).await,
    }
}

fn list(manifest: &Manifest) -> anyhow::Result<ExitCode> {
    let mut out = std::io::stdout().lock();
    for model in &manifest.models {
        let bytes: u64 = model.files.iter().map(|file| file.size).sum();
        writeln!(
            out,
            "{:<36} {:>8.1} MB  {}",
            model.id,
            megabytes(bytes),
            model.description
        )?;
    }
    Ok(ExitCode::SUCCESS)
}

async fn fetch(
    manifest: &Manifest,
    dest: Option<PathBuf>,
    ids: &[String],
) -> anyhow::Result<ExitCode> {
    let models: Vec<&Model> = if ids.is_empty() {
        manifest
            .models
            .iter()
            .filter(|model| !matches!(model.app, Some(ModelPart::Language | ModelPart::Vision)))
            .collect()
    } else {
        ids.iter()
            .map(|id| manifest.model(id))
            .collect::<Result<_, _>>()?
    };
    let dest = match dest {
        Some(dest) => dest,
        None => default_models_dir()?,
    };
    let installer = Installer::open(&dest)?;

    let mut failed = 0_usize;
    // Locked per line, never across a download: a lock held over an
    // `.await` would make the future not `Send` (see the test below).
    let mut out = std::io::stdout();
    for model in models {
        match installer.install(model).await {
            Ok(Outcome::AlreadyPresent) => writeln!(out, "present    {}", model.id)?,
            Ok(Outcome::Installed) => writeln!(out, "installed  {}", model.id)?,
            // No cancel token here: an install always runs to its end.
            Ok(Outcome::Stopped) => writeln!(out, "stopped    {}", model.id)?,
            Err(err) => {
                failed += 1;
                writeln!(out, "FAILED     {}: {err}", model.id)?;
            }
        }
    }
    writeln!(out, "models in {}", installer.dest().display())?;
    if failed > 0 {
        writeln!(out, "{failed} model(s) failed")?;
        return Ok(ExitCode::FAILURE);
    }
    Ok(ExitCode::SUCCESS)
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a size shown to one decimal place"
)]
fn megabytes(bytes: u64) -> f64 {
    bytes as f64 / 1_000_000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No lock is held across a download: the future of `fetch` can move
    /// between threads.
    #[test]
    fn fetch_holds_no_lock_across_a_download() {
        fn sendable<T: Send>(_: &T) {}
        let manifest = Manifest::bundled().unwrap();
        sendable(&fetch(&manifest, None, &[]));
    }
}
