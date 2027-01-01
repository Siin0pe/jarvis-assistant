//! `jarvis-models`: the development tool that downloads the models of
//! `models.lock` and checks them.
//!
//! ```text
//! jarvis-models list
//! jarvis-models fetch [--dest <folder>] [<id>…]
//! ```
//!
//! `fetch` installs every model but the language models and their vision
//! projectors (tens of gigabytes: name the ones wanted), or the ones named,
//! into `--dest`, by default the models folder the running application
//! records in `models-folder.txt` (refused if that folder is missing, so an
//! absent disk is never recreated: ADR-0243), else `<data>/models/`
//! (`JARVIS_DATA_DIR` moves the data folder). It goes on after a model fails
//! and exits with an error if any did. It reads the manifest built into the
//! binary.

#![forbid(unsafe_code)]
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context as _, bail};
use jarvis_models::{Installer, Manifest, Model, Outcome};
use jarvis_protocol::ModelPart;
use lexopt::prelude::{Long, Value, ValueExt};

/// The pointer `DataDir::create` writes in the data folder for the Windows
/// uninstaller (ADR-0243).
const MODELS_FOLDER_FILE: &str = "models-folder.txt";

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
    models_dir_from_data(&root)
}

/// Resolves the models folder from the data folder `root`: reads
/// `models-folder.txt` when present and refuses a pointed folder that does
/// not exist (ADR-0243: its disk may be absent, so it is never recreated);
/// without the pointer, returns `<root>/models`, which `Installer::open`
/// may create.
fn models_dir_from_data(root: &Path) -> anyhow::Result<PathBuf> {
    let pointer = root.join(MODELS_FOLDER_FILE);
    match fs::read(&pointer) {
        Ok(bytes) => {
            let folder = read_pointer(&bytes)?;
            let meta = fs::symlink_metadata(&folder).map_err(|err| {
                if err.kind() == std::io::ErrorKind::NotFound {
                    anyhow::anyhow!(
                        "{MODELS_FOLDER_FILE} points to missing folder {} \
                         (reconnect its disk, or pass --dest)",
                        folder.display()
                    )
                } else {
                    anyhow::Error::new(err).context(format!("cannot read {}", folder.display()))
                }
            })?;
            if meta.file_type().is_symlink() {
                bail!(
                    "{MODELS_FOLDER_FILE} points to symbolic link {}",
                    folder.display()
                );
            }
            if !meta.is_dir() {
                bail!(
                    "{MODELS_FOLDER_FILE} points to {}, which is not a folder",
                    folder.display()
                );
            }
            Ok(folder)
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(root.join("models")),
        Err(err) => Err(err).with_context(|| format!("cannot read {}", pointer.display())),
    }
}

/// The models folder `models-folder.txt` names: UTF-16LE with a BOM and a
/// line end, as `DataDir::create` writes it (ADR-0243).
fn read_pointer(bytes: &[u8]) -> anyhow::Result<PathBuf> {
    let Some(body) = bytes.strip_prefix(&[0xFF, 0xFE]) else {
        bail!("{MODELS_FOLDER_FILE} has no UTF-16LE BOM");
    };
    if body.len() % 2 != 0 {
        bail!("{MODELS_FOLDER_FILE} is not UTF-16LE");
    }
    let units: Vec<u16> = body
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&pair| u16::from_le_bytes(pair))
        .collect();
    let text = String::from_utf16(&units).context("models-folder.txt is not UTF-16LE")?;
    let text = text.trim_end_matches(['\r', '\n']);
    if text.is_empty() {
        bail!("{MODELS_FOLDER_FILE} is empty");
    }
    let folder: PathBuf = Path::new(text).components().collect();
    if !folder.is_absolute() {
        bail!("{MODELS_FOLDER_FILE} names a relative folder");
    }
    Ok(folder)
}

const USAGE: &str = "usage:
  jarvis-models list
  jarvis-models fetch [--dest <folder>] [<id>...]";

#[derive(Debug)]
enum Action {
    List,
    Fetch {
        dest: Option<PathBuf>,
        ids: Vec<String>,
    },
}

fn parse_args() -> anyhow::Result<Action> {
    let mut parser = lexopt::Parser::from_env();
    let mut action = match parser.next()? {
        Some(Value(word)) if word == "list" => Action::List,
        Some(Value(word)) if word == "fetch" => Action::Fetch {
            dest: None,
            ids: Vec::new(),
        },
        _ => bail!("{USAGE}"),
    };
    while let Some(arg) = parser.next()? {
        match (arg, &mut action) {
            (Long("dest"), Action::Fetch { dest, .. }) => *dest = Some(parser.value()?.into()),
            (Value(id), Action::Fetch { ids, .. }) => ids.push(id.string()?),
            (arg, _) => bail!("{}\n{USAGE}", arg.unexpected()),
        }
    }
    Ok(action)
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

    let action = parse_args()?;
    let manifest = Manifest::bundled()?;
    match action {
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
    use super::{MODELS_FOLDER_FILE, Manifest, fetch, models_dir_from_data, read_pointer};
    use std::fs;
    use std::path::Path;

    fn encode_pointer(folder: &Path) -> Vec<u8> {
        let mut bytes = vec![0xFF, 0xFE];
        for unit in folder.to_string_lossy().encode_utf16() {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        for unit in "\r\n".encode_utf16() {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        bytes
    }

    /// No lock is held across a download: the future of `fetch` can move
    /// between threads.
    #[test]
    fn fetch_holds_no_lock_across_a_download() {
        fn sendable<T: Send>(_: &T) {}
        let manifest = Manifest::bundled().unwrap();
        sendable(&fetch(&manifest, None, &[]));
    }

    #[test]
    fn the_pointer_is_read_as_utf16le_with_its_bom_and_line_end() {
        let folder = std::env::temp_dir().join("Jarvis").join("models");
        let bytes = encode_pointer(&folder);
        assert_eq!(read_pointer(&bytes).unwrap(), folder);
        assert!(read_pointer(&bytes[2..]).is_err(), "no BOM accepted");
        assert!(read_pointer(&[0xFF, 0xFE, 0x00]).is_err());
    }

    #[test]
    fn a_missing_folder_named_by_the_pointer_is_refused_and_never_created() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("data");
        fs::create_dir_all(&data).unwrap();
        // Without a pointer, the default `<data>/models` is returned even
        // before it exists so `Installer::open` can create it.
        assert_eq!(models_dir_from_data(&data).unwrap(), data.join("models"));

        let missing = temp.path().join("unplugged").join("Jarvis").join("models");
        fs::write(data.join(MODELS_FOLDER_FILE), encode_pointer(&missing)).unwrap();
        assert!(models_dir_from_data(&data).is_err());
        assert!(!missing.exists(), "the missing pointed folder was created");

        fs::create_dir_all(&missing).unwrap();
        assert_eq!(models_dir_from_data(&data).unwrap(), missing);

        let file = temp.path().join("not-a-dir");
        fs::write(&file, b"file").unwrap();
        fs::write(data.join(MODELS_FOLDER_FILE), encode_pointer(&file)).unwrap();
        assert!(models_dir_from_data(&data).is_err());
    }
}
