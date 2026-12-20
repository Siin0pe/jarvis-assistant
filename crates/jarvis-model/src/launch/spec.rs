//! One checked launch of `llama-server`: its arguments and its API key.

use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};

use jarvis_protocol::{ModelProfile, ProfileOrigin, ScreenReading};

use super::base_url::{HOST, local_port};
use super::error::ProfileError;
use super::paths::{folder, model_file};
use crate::server_log::LOG_FORMAT_ARGS;

/// One checked launch of `llama-server`: program, arguments and API key.
///
/// Its `Debug` output hides the key.
#[derive(Clone, PartialEq, Eq)]
pub struct LaunchSpec {
    /// The `llama-server` executable.
    pub program: PathBuf,
    /// Its arguments. They never hold the key.
    pub args: Vec<OsString>,
    /// The port it listens on, on 127.0.0.1.
    pub port: u16,
    /// `http://127.0.0.1:<port>`, without a trailing slash.
    pub base_url: String,
    /// The API key, passed as [`API_KEY_ENV`](super::API_KEY_ENV).
    pub api_key: String,
}

impl fmt::Debug for LaunchSpec {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LaunchSpec")
            .field("program", &self.program)
            .field("args", &self.args)
            .field("port", &self.port)
            .field("base_url", &self.base_url)
            .field("api_key", &"<hidden>")
            .finish()
    }
}

impl LaunchSpec {
    /// Checks `profile` and builds the command line.
    ///
    /// Blocking: it checks each model file on the disk (`is_file`), so an
    /// async caller runs it on a blocking thread, as the supervisor does.
    ///
    /// Settings from spec §6.3: `--jinja`, the profile's context size, KV cache
    /// `q8_0`, flash attention on. GPU layers are left to llama-server, whose
    /// defaults (`-ngl auto`, `--fit on`) put every layer on the GPU when it
    /// fits, with 1,024 MiB left free, and offload the rest (ADR-0088):
    ///
    /// - the vision projector runs on the processor (`--no-mmproj-offload`):
    ///   on the GPU, llama-server adds its worst case (1,124 MiB for
    ///   Qwen3.5-9B's) to the memory `--fit` leaves free, which sends layers
    ///   of the language model to the processor on every card of the
    ///   catalogue and slows every answer, for a projector that reads only
    ///   screen captures;
    /// - each image is read in `reading`'s visual tokens at most
    ///   (`--image-max-tokens`, [`ScreenReading::image_max_tokens`]): the
    ///   user's « Lecture de l'écran », fast or precise;
    /// - one slot (`--parallel 1`): Jarvis runs one turn at a time, and each
    ///   slot of the default four holds a recurrent state of its own;
    /// - the log's line shape that `server_log` reads.
    ///
    /// # Errors
    ///
    /// A [`ProfileError`] when the profile is not local, its base URL is not
    /// `http://127.0.0.1:<port>`, a model file name is not a plain file name
    /// or is missing from `models_dir`, the GGUF path the user brought is not
    /// absolute or is missing, or the context size is zero.
    pub fn new(
        profile: &ModelProfile,
        reading: ScreenReading,
        program: &Path,
        models_dir: &Path,
        api_key: String,
    ) -> Result<Self, ProfileError> {
        if !profile.local {
            return Err(ProfileError::NotLocal(profile.name.as_str().to_owned()));
        }
        if profile.ctx_size == 0 {
            return Err(ProfileError::ZeroContext);
        }
        let port = local_port(&profile.base_url)?;
        // A GGUF file the user brought is read where it is, by its absolute
        // path; a profile of the catalogue reads its files in
        // `<models>/<id>/` (ADR-0047), and a manual profile in `<models>/`.
        let (model, mmproj) = match &profile.origin {
            ProfileOrigin::Brought { model_path } => {
                let file = Path::new(model_path);
                if !file.is_absolute() {
                    return Err(ProfileError::BadModelPath(model_path.clone()));
                }
                if !file.is_file() {
                    return Err(ProfileError::MissingFile(file.to_owned()));
                }
                (file.to_owned(), None)
            }
            ProfileOrigin::Catalogue {
                model_id,
                mmproj_id,
            } => {
                let language_folder = folder(models_dir, Some(model_id.as_str()))?;
                let vision_folder = match mmproj_id.as_deref() {
                    Some(id) => folder(models_dir, Some(id))?,
                    None => language_folder.clone(),
                };
                let model = model_file(&language_folder, &profile.model)?;
                let mmproj = profile
                    .mmproj
                    .as_deref()
                    .map(|name| model_file(&vision_folder, name))
                    .transpose()?;
                (model, mmproj)
            }
            ProfileOrigin::Manual => {
                let language_folder = folder(models_dir, None)?;
                let model = model_file(&language_folder, &profile.model)?;
                let mmproj = profile
                    .mmproj
                    .as_deref()
                    .map(|name| model_file(&language_folder, name))
                    .transpose()?;
                (model, mmproj)
            }
        };

        let mut args: Vec<OsString> = vec![
            "--host".into(),
            HOST.into(),
            "--port".into(),
            port.to_string().into(),
            "--model".into(),
            model.into(),
        ];
        if let Some(mmproj) = mmproj {
            args.extend([
                "--mmproj".into(),
                mmproj.into(),
                "--no-mmproj-offload".into(),
                "--image-max-tokens".into(),
                reading.image_max_tokens().to_string().into(),
            ]);
        }
        args.extend(
            [
                "--jinja",
                "--ctx-size",
                &profile.ctx_size.to_string(),
                "--cache-type-k",
                "q8_0",
                "--cache-type-v",
                "q8_0",
                "--flash-attn",
                "on",
                "--parallel",
                "1",
                "--no-webui",
            ]
            .map(OsString::from),
        );
        args.extend(LOG_FORMAT_ARGS.map(OsString::from));
        Ok(Self {
            program: program.to_owned(),
            args,
            port,
            base_url: format!("http://{HOST}:{port}"),
            api_key,
        })
    }
}

#[cfg(test)]
mod tests;
