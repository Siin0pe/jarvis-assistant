//! Turns a [`ModelProfile`] into a checked `llama-server` command line.

use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};

use jarvis_protocol::ModelProfile;
use url::Url;

/// Environment variable through which llama-server reads its API key.
///
/// The key goes through the environment, not the command line, which other
/// processes of the machine can read.
pub const API_KEY_ENV: &str = "LLAMA_API_KEY";

/// The only host llama-server may listen on (ADR-0002).
const HOST: &str = "127.0.0.1";

/// Why a profile cannot be served.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProfileError {
    /// `local` is false: lot 1 has no online model.
    #[error("profile {0} is not local")]
    NotLocal(String),
    /// The base URL is not `http://127.0.0.1:<port>`.
    #[error("base url {0} must be http://127.0.0.1:<port>")]
    BadBaseUrl(String),
    /// A model file is not a plain file name inside the models folder.
    #[error("model file name {0:?} must be a plain file name")]
    BadFileName(String),
    /// The GGUF path the user brought is not an absolute path.
    #[error("model path {0:?} must be an absolute path")]
    BadModelPath(String),
    /// A `models.lock` id is not a plain folder name.
    #[error("model id {0:?} must be a plain folder name")]
    BadModelId(String),
    /// A model file is not in the models folder.
    #[error("model file {} is missing", .0.display())]
    MissingFile(PathBuf),
    /// The context size is zero.
    #[error("context size must be above zero")]
    ZeroContext,
}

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
    /// The API key, passed as [`API_KEY_ENV`].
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
    /// async caller runs it on a blocking thread, as the supervisor does
    /// (JAR-120).
    ///
    /// Settings from spec §6.3: `--jinja`, the profile's context size, KV cache
    /// `q8_0`, flash attention on. GPU layers are left to llama-server, whose
    /// defaults (`-ngl auto`, `--fit on`) put every layer on the GPU when it
    /// fits and offload the rest.
    ///
    /// # Errors
    ///
    /// A [`ProfileError`] when the profile is not local, its base URL is not
    /// `http://127.0.0.1:<port>`, a model file name is not a plain file name
    /// or is missing from `models_dir`, the GGUF path the user brought is not
    /// absolute or is missing, or the context size is zero.
    pub fn new(
        profile: &ModelProfile,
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
        // path (JAR-265); a profile of the catalogue reads its files in
        // `<models>/<id>/` (ADR-0047), or `<models>/` for a hand-placed one.
        let (model, mmproj) = if let Some(path) = profile.model_path.as_deref() {
            let file = Path::new(path);
            if !file.is_absolute() {
                return Err(ProfileError::BadModelPath(path.to_owned()));
            }
            if !file.is_file() {
                return Err(ProfileError::MissingFile(file.to_owned()));
            }
            (file.to_owned(), None)
        } else {
            let language_folder = folder(models_dir, profile.model_id.as_deref())?;
            let vision_folder = match profile.mmproj_id.as_deref() {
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
            args.extend(["--mmproj".into(), mmproj.into()]);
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
                "--no-webui",
            ]
            .map(OsString::from),
        );
        Ok(Self {
            program: program.to_owned(),
            args,
            port,
            base_url: format!("http://{HOST}:{port}"),
            api_key,
        })
    }
}

/// A new random API key: 32 bytes from the operating system, in hex.
pub(crate) fn new_api_key() -> Result<String, getrandom::Error> {
    let (a, b, c, d) = (
        getrandom::u64()?,
        getrandom::u64()?,
        getrandom::u64()?,
        getrandom::u64()?,
    );
    Ok(format!("{a:016x}{b:016x}{c:016x}{d:016x}"))
}

/// The port of `http://127.0.0.1:<port>`; anything else is refused.
fn local_port(base_url: &str) -> Result<u16, ProfileError> {
    let bad = || ProfileError::BadBaseUrl(base_url.to_owned());
    let url = Url::parse(base_url).map_err(|_unparsable| bad())?;
    let plain = url.scheme() == "http"
        && url.host_str() == Some(HOST)
        && url.username().is_empty()
        && url.password().is_none()
        && url.path() == "/"
        && url.query().is_none()
        && url.fragment().is_none();
    match url.port() {
        Some(port) if plain && port != 0 => Ok(port),
        _ => Err(bad()),
    }
}

/// Whether `name` is one name, not a path: no separator, no drive, not `.`
/// or `..`.
fn is_plain(name: &str) -> bool {
    !name.is_empty()
        && !name.contains(['/', '\\', ':'])
        && name != "."
        && name != ".."
        && Path::new(name).file_name().is_some_and(|file| file == name)
}

/// The folder of the model `id` in `models_dir`: `models_dir/id`, or
/// `models_dir` itself when there is no id.
fn folder(models_dir: &Path, id: Option<&str>) -> Result<PathBuf, ProfileError> {
    match id {
        None => Ok(models_dir.to_owned()),
        Some(id) if is_plain(id) => Ok(models_dir.join(id)),
        Some(id) => Err(ProfileError::BadModelId(id.to_owned())),
    }
}

/// `models_dir/name`, once `name` is a plain file name and the file exists.
fn model_file(models_dir: &Path, name: &str) -> Result<PathBuf, ProfileError> {
    if !is_plain(name) {
        return Err(ProfileError::BadFileName(name.to_owned()));
    }
    let path = models_dir.join(name);
    if path.is_file() {
        Ok(path)
    } else {
        Err(ProfileError::MissingFile(path))
    }
}

#[cfg(test)]
mod tests;
