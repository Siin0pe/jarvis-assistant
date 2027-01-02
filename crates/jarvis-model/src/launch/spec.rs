//! One checked launch of `llama-server`: its arguments and its API key.

use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};

use jarvis_protocol::{ModelProfile, ProfileOrigin, ScreenReading};

use super::base_url::{HOST, local_port};
use super::error::ProfileError;
use super::paths::{folder, model_file};
use crate::devices::Placement;
use crate::server_log::LOG_FORMAT_ARGS;

/// What a `llama-server` is launched for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ServerRole {
    /// Answering: the language model of a profile.
    #[default]
    Chat,
    /// Reading what short texts mean (`/v1/embeddings`).
    Embeddings,
}

impl ServerRole {
    /// The arguments of this role alone, for a context of `ctx_size` tokens.
    fn args(self, ctx_size: u32) -> Vec<OsString> {
        let ctx_size = ctx_size.to_string();
        let args: &[&str] = match self {
            Self::Chat => &[
                "--jinja",
                "--ctx-size",
                &ctx_size,
                "--cache-type-k",
                "q8_0",
                "--cache-type-v",
                "q8_0",
                "--flash-attn",
                "on",
                "--moe-cache-fit",
                "--parallel",
                "4",
                "--kv-unified",
                "--no-webui",
            ],
            Self::Embeddings => &[
                "--embeddings",
                "--ctx-size",
                &ctx_size,
                "--batch-size",
                &ctx_size,
                "--ubatch-size",
                &ctx_size,
                "--threads",
                EMBEDDING_THREADS,
                "--no-webui",
            ],
        };
        args.iter().map(OsString::from).collect()
    }
}

/// The threads of a server that reads short texts on the processor: the turn
/// waits for it, and the voice runs beside it (measure:
/// `docs/architecture/core.md`).
const EMBEDDING_THREADS: &str = "4";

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
    /// defaults (`-ngl auto`, `--fit on`, `--op-offload`) put every layer on
    /// the GPU when it fits, with 1,024 MiB left free, and automatically
    /// offload excess weights to system RAM when the model is larger than the
    /// card (ADR-0242):
    ///
    /// - the vision projector runs on the graphics card (`--mmproj-offload`):
    ///   all vision encoding and compute stay on the GPU rather than the CPU,
    ///   and `--fit` reserves its memory before placing language weights;
    /// - mixture-of-experts models get `--moe-cache-fit` (with llama-server's
    ///   default `--moe-cache-cpu-share 0`): when one exceeds free GPU memory,
    ///   its dense weights, KV cache, compute and dynamic expert cache stay on
    ///   the GPU while excess experts sit in RAM; on dense models the flag is a
    ///   no-op and `--fit on` handles automatic layer offloading;
    /// - each image is read in `reading`'s visual tokens at most
    ///   (`--image-max-tokens`, [`ScreenReading::image_max_tokens`]): the
    ///   user's « Lecture de l'écran », fast or precise;
    /// - four slots (`--parallel 4`) with a unified KV cache
    ///   (`--kv-unified`): the short request that judges a sentence heard
    ///   while a turn runs shares the server with the turn. Without the
    ///   unified cache, llama.cpp splits `--ctx-size` across the sequences
    ///   (`n_ctx_seq = n_ctx / n_seq_max` in `llama-context.cpp`, b13551),
    ///   and the main turn would lose three quarters of its context.
    /// - the log's line shape that `server_log` reads.
    ///
    /// For [`ServerRole::Embeddings`], a text must fit one batch, so the batch
    /// is as large as the context.
    ///
    /// # Errors
    ///
    /// A [`ProfileError`] when the profile is not local, its base URL is not
    /// `http://127.0.0.1:<port>`, a model file name is not a plain file name
    /// or is missing from `models_dir`, the GGUF path the user brought is not
    /// absolute or is missing, or the context size is zero.
    pub fn new(
        role: ServerRole,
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
        // `<models>/<id>/` (ADR-0243), and a manual profile in `<models>/`.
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
                "--mmproj-offload".into(),
                "--image-max-tokens".into(),
                reading.image_max_tokens().to_string().into(),
            ]);
        }
        args.extend(role.args(profile.ctx_size));
        args.extend(LOG_FORMAT_ARGS.map(OsString::from));
        Ok(Self {
            // A copy: the spec owns its program.
            program: program.to_owned(),
            args,
            port,
            base_url: format!("http://{HOST}:{port}"),
            api_key,
        })
    }

    /// The same launch, computing on `placement` (`--device`); `None` leaves
    /// the card to llama-server. The vision projector follows it, to the
    /// processor too, whatever `--mmproj-offload` says (`common/arg.cpp` at
    /// b13551).
    #[must_use]
    pub fn on(mut self, placement: Option<Placement>) -> Self {
        if let Some(placement) = placement {
            self.args
                .extend(["--device".into(), placement.to_string().into()]);
        }
        self
    }
}

#[cfg(test)]
mod tests;
