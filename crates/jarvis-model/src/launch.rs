//! Turns a [`ModelProfile`] into a checked `llama-server` command line.

use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};

use jarvis_protocol::ModelProfile;
use reqwest::Url;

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
    /// Settings from spec §6.3: `--jinja`, the profile's context size, KV cache
    /// `q8_0`, flash attention on. GPU layers are left to llama-server, whose
    /// defaults (`-ngl auto`, `--fit on`) put every layer on the GPU when it
    /// fits and offload the rest.
    ///
    /// # Errors
    ///
    /// A [`ProfileError`] when the profile is not local, its base URL is not
    /// `http://127.0.0.1:<port>`, a model file name is not a plain file name
    /// or is missing from `models_dir`, or the context size is zero.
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
        let model = model_file(models_dir, &profile.model)?;
        let mmproj = profile
            .mmproj
            .as_deref()
            .map(|name| model_file(models_dir, name))
            .transpose()?;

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

/// `models_dir/name`, once `name` is a plain file name and the file exists.
fn model_file(models_dir: &Path, name: &str) -> Result<PathBuf, ProfileError> {
    let plain = !name.is_empty()
        && !name.contains(['/', '\\', ':'])
        && name != "."
        && name != ".."
        && Path::new(name).file_name().is_some_and(|file| file == name);
    if !plain {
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
mod tests {
    use super::*;
    use jarvis_protocol::{ModelProfileId, ProfileKind};

    fn profile() -> ModelProfile {
        ModelProfile {
            name: ModelProfileId::new("local"),
            kind: ProfileKind::Standard,
            base_url: "http://127.0.0.1:8080".into(),
            model: "model.gguf".into(),
            mmproj: Some("mmproj.gguf".into()),
            ctx_size: 32_768,
            local: true,
        }
    }

    fn models() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("model.gguf"), b"").unwrap();
        std::fs::write(dir.path().join("mmproj.gguf"), b"").unwrap();
        dir
    }

    fn spec(profile: &ModelProfile, dir: &Path) -> Result<LaunchSpec, ProfileError> {
        LaunchSpec::new(profile, Path::new("llama-server.exe"), dir, "k3y".into())
    }

    fn args(spec: &LaunchSpec) -> Vec<String> {
        spec.args
            .iter()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect()
    }

    fn has_pair(args: &[String], flag: &str, value: &str) -> bool {
        args.windows(2)
            .any(|pair| pair[0] == flag && pair[1] == value)
    }

    #[test]
    fn builds_the_spec_settings() {
        let dir = models();
        let spec = spec(&profile(), dir.path()).unwrap();
        let args = args(&spec);
        assert!(has_pair(&args, "--host", "127.0.0.1"));
        assert!(has_pair(&args, "--port", "8080"));
        assert!(has_pair(&args, "--ctx-size", "32768"));
        assert!(has_pair(&args, "--cache-type-k", "q8_0"));
        assert!(has_pair(&args, "--cache-type-v", "q8_0"));
        assert!(has_pair(&args, "--flash-attn", "on"));
        assert!(args.contains(&"--jinja".to_owned()));
        assert!(args.contains(&"--no-webui".to_owned()));
        let model = dir.path().join("model.gguf");
        assert!(has_pair(&args, "--model", &model.to_string_lossy()));
        assert!(args.contains(&"--mmproj".to_owned()));
        assert_eq!(spec.base_url, "http://127.0.0.1:8080");
    }

    #[test]
    fn leaves_gpu_layers_to_llama_server() {
        let dir = models();
        let args = args(&spec(&profile(), dir.path()).unwrap());
        for flag in ["-ngl", "--gpu-layers", "--n-gpu-layers", "--fit"] {
            assert!(!args.contains(&flag.to_owned()), "{flag} passed");
        }
    }

    #[test]
    fn keeps_the_key_out_of_the_command_line_and_debug() {
        let dir = models();
        let spec = spec(&profile(), dir.path()).unwrap();
        assert!(!args(&spec).iter().any(|arg| arg.contains("k3y")));
        assert!(!format!("{spec:?}").contains("k3y"));
    }

    #[test]
    fn mmproj_is_optional() {
        let dir = models();
        let mut profile = profile();
        profile.mmproj = None;
        assert!(!args(&spec(&profile, dir.path()).unwrap()).contains(&"--mmproj".to_owned()));
    }

    #[test]
    fn refuses_a_base_url_with_a_query_or_a_fragment() {
        let dir = models();
        for url in [
            "http://127.0.0.1:8080?x=1",
            "http://127.0.0.1:8080?",
            "http://127.0.0.1:8080#x",
            "http://127.0.0.1:8080#",
        ] {
            let mut profile = profile();
            profile.base_url = url.into();
            assert!(
                matches!(spec(&profile, dir.path()), Err(ProfileError::BadBaseUrl(_))),
                "{url:?} accepted"
            );
        }
    }

    #[test]
    fn refuses_a_base_url_with_a_password() {
        let dir = models();
        let mut profile = profile();
        // An empty user name: only the password check can refuse it.
        profile.base_url = "http://:secret@127.0.0.1:8080".into();
        assert!(
            matches!(spec(&profile, dir.path()), Err(ProfileError::BadBaseUrl(_))),
            "a base url with a password was accepted"
        );
    }

    #[test]
    fn refuses_a_model_name_that_is_a_folder() {
        let dir = models();
        std::fs::create_dir(dir.path().join("folder.gguf")).unwrap();
        let mut profile = profile();
        profile.model = "folder.gguf".into();
        assert_eq!(
            spec(&profile, dir.path()),
            Err(ProfileError::MissingFile(dir.path().join("folder.gguf")))
        );
    }

    #[test]
    fn refuses_a_mmproj_name_that_leaves_the_models_folder() {
        let dir = models();
        let mut profile = profile();
        profile.mmproj = Some("../mmproj.gguf".into());
        assert_eq!(
            spec(&profile, dir.path()),
            Err(ProfileError::BadFileName("../mmproj.gguf".into()))
        );
    }

    #[test]
    fn checks_the_local_flag_before_the_context_size() {
        let dir = models();
        let mut profile = profile();
        profile.local = false;
        profile.ctx_size = 0;
        assert!(
            matches!(spec(&profile, dir.path()), Err(ProfileError::NotLocal(_))),
            "a profile that is both remote and empty reported the second fault"
        );
    }

    #[test]
    fn refuses_a_profile_that_is_not_local() {
        let dir = models();
        let mut profile = profile();
        profile.local = false;
        assert!(matches!(
            spec(&profile, dir.path()),
            Err(ProfileError::NotLocal(_))
        ));
    }

    #[test]
    fn refuses_any_other_base_url() {
        let dir = models();
        for url in [
            "http://0.0.0.0:8080",
            "http://localhost:8080",
            "http://192.168.1.2:8080",
            "https://127.0.0.1:8080",
            "http://127.0.0.1",
            "http://127.0.0.1:0",
            "http://127.0.0.1:8080/v1",
            "http://user@127.0.0.1:8080",
            "not a url",
        ] {
            let mut profile = profile();
            profile.base_url = url.into();
            assert!(
                matches!(spec(&profile, dir.path()), Err(ProfileError::BadBaseUrl(_))),
                "{url} accepted"
            );
        }
    }

    #[test]
    fn accepts_a_trailing_slash() {
        let dir = models();
        let mut profile = profile();
        profile.base_url = "http://127.0.0.1:8080/".into();
        assert_eq!(
            spec(&profile, dir.path()).unwrap().base_url,
            "http://127.0.0.1:8080"
        );
    }

    #[test]
    fn refuses_file_names_that_leave_the_models_folder() {
        let dir = models();
        for name in [
            "",
            ".",
            "..",
            "../model.gguf",
            "sub/model.gguf",
            r"sub\model.gguf",
            r"C:\model.gguf",
            "C:model.gguf",
        ] {
            let mut profile = profile();
            profile.model = name.into();
            assert!(
                matches!(
                    spec(&profile, dir.path()),
                    Err(ProfileError::BadFileName(_))
                ),
                "{name:?} accepted"
            );
        }
    }

    #[test]
    fn refuses_a_missing_model_file() {
        let dir = models();
        let mut profile = profile();
        profile.mmproj = Some("absent.gguf".into());
        assert_eq!(
            spec(&profile, dir.path()),
            Err(ProfileError::MissingFile(dir.path().join("absent.gguf")))
        );
    }

    #[test]
    fn refuses_a_zero_context() {
        let dir = models();
        let mut profile = profile();
        profile.ctx_size = 0;
        assert_eq!(spec(&profile, dir.path()), Err(ProfileError::ZeroContext));
    }

    #[test]
    fn api_keys_are_random_and_long() {
        let first = new_api_key().unwrap();
        let second = new_api_key().unwrap();
        assert_eq!(first.len(), 64);
        assert!(first.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(first, second);
    }
}
