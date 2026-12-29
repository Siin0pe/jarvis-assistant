//! Local MCP servers over stdio (ADR-0181): a program the user added, run
//! without a shell, with the environment reduced to the MCP SDK's list plus
//! the variables they gave, its own folder first in `PATH`. Its error output
//! is never logged, and it gets neither notices nor elicitation.

use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use jarvis_process::{Child, Environment, Pipes, Program};
use jarvis_protocol::{
    ConnectError, ConnectionArgument, ConnectionCommand, ConnectionEnvName, ConnectionFailure,
    ConnectionId, ConnectionSecret, ConnectionVault, McpSession,
};
use rmcp::model::ClientConfig;
use rmcp::service::{ClientLifecycleMode, serve_client_with_lifecycle_and_ct};
use tokio_util::sync::CancellationToken;

use crate::convert;
use crate::session::RmcpSession;

/// The variables the MCP TypeScript SDK inherits by default
/// (`DEFAULT_INHERITED_ENV_VARS`, `stdio.ts` v1.x): a server gets these from
/// Jarvis's environment and nothing else, beside the user's variables.
#[cfg(not(windows))]
const INHERITED_UNIX: &[&str] = &["HOME", "LOGNAME", "PATH", "SHELL", "TERM", "USER"];
#[cfg(windows)]
const INHERITED_WINDOWS: &[&str] = &[
    "APPDATA",
    "HOMEDRIVE",
    "HOMEPATH",
    "LOCALAPPDATA",
    "PATH",
    "PROCESSOR_ARCHITECTURE",
    "SYSTEMDRIVE",
    "SYSTEMROOT",
    "TEMP",
    "USERNAME",
    "USERPROFILE",
    "PROGRAMFILES",
];

/// Windows' usual executable extensions, when `PATHEXT` is not set.
#[cfg(windows)]
const DEFAULT_PATHEXT: &str = ".COM;.EXE;.BAT;.CMD";

fn failed(failure: ConnectionFailure, detail: &str) -> ConnectError {
    ConnectError::Failed {
        failure,
        detail: detail.to_owned(),
    }
}

fn inherited_names() -> &'static [&'static str] {
    #[cfg(windows)]
    {
        INHERITED_WINDOWS
    }
    #[cfg(not(windows))]
    {
        INHERITED_UNIX
    }
}

/// Connects to a local connection's server: finds its program, builds its
/// reduced environment from the vault, starts it through `jarvis-process`
/// without a shell, and speaks MCP over its pipes.
pub(super) async fn connect(
    vault: &Arc<dyn ConnectionVault>,
    id: &ConnectionId,
    command: &ConnectionCommand,
    args: &[ConnectionArgument],
    env: &[ConnectionEnvName],
    client_info: ClientConfig,
) -> Result<Box<dyn McpSession>, ConnectError> {
    // Copy: the blocking lookup owns the command name.
    let to_find = command.clone();
    let program_path = match tokio::task::spawn_blocking(move || resolve_program(&to_find)).await {
        Ok(Some(path)) => path,
        Ok(None) => {
            return Err(failed(
                ConnectionFailure::CommandNotFound,
                "the program was not found in PATH or at its path",
            ));
        }
        Err(_ended) => {
            return Err(failed(
                ConnectionFailure::Unreachable,
                "the program lookup thread ended",
            ));
        }
    };
    let variables = environment(vault, id, env, &program_path).await?;
    let program = Program {
        path: program_path.clone(),
        args: args
            .iter()
            .map(|arg| OsString::from(arg.as_str()))
            .collect(),
        env: variables,
        environment: Environment::Explicit,
    };
    // Cancel safe: dropping `child` kills the process.
    let mut child = Child::spawn(program, Pipes::Stdio)
        .await
        .map_err(|err| start_failure(&program_path, &err))?;
    let (Some(stdin), Some(stdout)) = (child.take_stdin(), child.take_stdout()) else {
        return Err(failed(
            ConnectionFailure::Unreachable,
            "the program's standard input or output is missing",
        ));
    };
    let stop = CancellationToken::new();
    let service = serve_client_with_lifecycle_and_ct(
        client_info,
        (stdout, stdin),
        ClientLifecycleMode::Initialize,
        stop.child_token(),
    )
    .await
    .map_err(|err| super::failure::initialization(&err))?;
    let listed = service
        .peer()
        .list_all_tools()
        .await
        .map_err(|err| super::failure::request(&err))?;
    let tools = listed.into_iter().map(convert::tool_spec).collect();
    tracing::info!(connection_id = %id, "MCP server local connected");
    Ok(Box::new(
        RmcpSession::run(
            id.owner(),
            id.to_string(),
            tools,
            Some(child),
            service,
            stop,
        )
        .without_approval(),
    ))
}

/// Why starting `path` failed, saying so when Windows refuses an argument
/// of a `.cmd` or `.bat` script.
fn start_failure(path: &Path, err: &io::Error) -> ConnectError {
    if err.kind() == io::ErrorKind::NotFound {
        return failed(
            ConnectionFailure::CommandNotFound,
            "the program was not found at its path",
        );
    }
    let extension = path
        .extension()
        .and_then(OsStr::to_str)
        .unwrap_or_default()
        .to_ascii_lowercase();
    if matches!(extension.as_str(), "cmd" | "bat") && err.kind() == io::ErrorKind::InvalidInput {
        return failed(
            ConnectionFailure::ArgumentRefused,
            &format!("Windows refuses an argument for a .{extension} script"),
        );
    }
    failed(
        ConnectionFailure::Unreachable,
        &format!("the program could not start ({:?})", err.kind()),
    )
}

/// The program `command` names: its path when it has one, else the first
/// executable `command` of `PATH`, with `PATHEXT` on Windows.
fn resolve_program(command: &ConnectionCommand) -> Option<PathBuf> {
    let path = std::env::var_os("PATH");
    let pathext = std::env::var_os("PATHEXT");
    resolve_with(command.as_str(), path.as_deref(), pathext.as_deref())
}

fn resolve_with(command: &str, path: Option<&OsStr>, pathext: Option<&OsStr>) -> Option<PathBuf> {
    let given = Path::new(command);
    let explicit_path = given.is_absolute()
        || given.components().count() > 1
        || command.chars().any(std::path::is_separator);
    if explicit_path {
        return candidates(given.to_path_buf(), pathext)
            .into_iter()
            .find(|candidate| is_executable(candidate));
    }
    let path = path?;
    for folder in std::env::split_paths(path) {
        if folder.as_os_str().is_empty() {
            continue;
        }
        let found = candidates(folder.join(given), pathext)
            .into_iter()
            .find(|candidate| is_executable(candidate));
        if found.is_some() {
            return found;
        }
    }
    None
}

#[cfg(windows)]
fn candidates(path: PathBuf, pathext: Option<&OsStr>) -> Vec<PathBuf> {
    let mut found = Vec::new();
    if path.extension().is_some() {
        found.push(path.clone());
    }
    let pathext = pathext
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| OsStr::new(DEFAULT_PATHEXT));
    for extension in pathext
        .to_string_lossy()
        .split(';')
        .filter(|extension| !extension.is_empty())
    {
        let mut name = path.as_os_str().to_os_string();
        name.push(extension);
        found.push(PathBuf::from(name));
    }
    if found.is_empty() {
        found.push(path);
    }
    found
}

#[cfg(not(windows))]
fn candidates(path: PathBuf, _pathext: Option<&OsStr>) -> Vec<PathBuf> {
    vec![path]
}

fn is_executable(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        path.metadata()
            .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
    }
    #[cfg(windows)]
    {
        path.is_file()
    }
}

/// The child's environment: the MCP SDK's inherited list, the variables from
/// the vault, and the program's folder first in `PATH`.
async fn environment(
    vault: &Arc<dyn ConnectionVault>,
    id: &ConnectionId,
    env: &[ConnectionEnvName],
    program_path: &Path,
) -> Result<Vec<(OsString, OsString)>, ConnectError> {
    let mut variables: Vec<(OsString, OsString)> = Vec::new();
    for &name in inherited_names() {
        if let Some(value) = std::env::var_os(name)
            && !value.as_encoded_bytes().starts_with(b"()")
        {
            set_env(&mut variables, OsString::from(name), value);
        }
    }
    for name in env {
        let value = load_secret(vault, id, name).await?;
        set_env(
            &mut variables,
            OsString::from(name.as_str()),
            OsString::from(value),
        );
    }
    let existing = get_env(&variables, OsStr::new("PATH")).map(OsStr::to_os_string);
    let folder = program_path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let folder = std::path::absolute(folder).unwrap_or_else(|_| folder.to_path_buf());
    let mut path = folder.into_os_string();
    if let Some(existing) = existing
        && !existing.is_empty()
    {
        path.push(if cfg!(windows) { ";" } else { ":" });
        path.push(existing);
    }
    set_env(&mut variables, OsString::from("PATH"), path);
    Ok(variables)
}

async fn load_secret(
    vault: &Arc<dyn ConnectionVault>,
    id: &ConnectionId,
    name: &ConnectionEnvName,
) -> Result<String, ConnectError> {
    let vault = Arc::clone(vault);
    let id = id.clone();
    let secret = ConnectionSecret::Environment(name.clone());
    match tokio::task::spawn_blocking(move || vault.load(&id, &secret)).await {
        Ok(Ok(Some(value))) => Ok(value),
        Ok(Ok(None)) => Err(failed(
            ConnectionFailure::VaultUnavailable,
            "an environment variable is missing from the vault",
        )),
        Ok(Err(_err)) => Err(failed(
            ConnectionFailure::VaultUnavailable,
            "the credential store failed to read an environment variable",
        )),
        Err(_ended) => Err(failed(
            ConnectionFailure::VaultUnavailable,
            "the credential store's thread ended",
        )),
    }
}

fn same_name(a: &OsStr, b: &OsStr) -> bool {
    #[cfg(windows)]
    {
        a.to_string_lossy()
            .eq_ignore_ascii_case(&b.to_string_lossy())
    }
    #[cfg(not(windows))]
    {
        a == b
    }
}

fn set_env(variables: &mut Vec<(OsString, OsString)>, name: OsString, value: OsString) {
    if let Some((_, current)) = variables.iter_mut().find(|(key, _)| same_name(key, &name)) {
        *current = value;
    } else {
        variables.push((name, value));
    }
}

fn get_env<'a>(variables: &'a [(OsString, OsString)], name: &OsStr) -> Option<&'a OsStr> {
    variables
        .iter()
        .find(|(key, _)| same_name(key, name))
        .map(|(_, value)| value.as_os_str())
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use jarvis_protocol::StoreError;

    #[cfg(unix)]
    use super::PathBuf;
    use super::{
        Arc, ConnectError, ConnectionEnvName, ConnectionFailure, ConnectionId, ConnectionSecret,
        ConnectionVault, OsStr, Path, environment, get_env, inherited_names, io, resolve_with,
        same_name, start_failure,
    };

    struct StaticVault(HashMap<(ConnectionId, ConnectionSecret), String>);

    impl ConnectionVault for StaticVault {
        fn load(
            &self,
            id: &ConnectionId,
            secret: &ConnectionSecret,
        ) -> Result<Option<String>, StoreError> {
            Ok(self.0.get(&(id.clone(), secret.clone())).cloned())
        }

        fn save(
            &self,
            _id: &ConnectionId,
            _secret: &ConnectionSecret,
            _value: &str,
        ) -> Result<(), StoreError> {
            Ok(())
        }

        fn clear(&self, _id: &ConnectionId, _secret: &ConnectionSecret) -> Result<(), StoreError> {
            Ok(())
        }
    }

    #[cfg(unix)]
    fn executable(dir: &Path, name: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt as _;
        let path = dir.join(name);
        std::fs::write(&path, "#!/bin/sh\n").unwrap();
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&path, permissions).unwrap();
        path
    }

    #[cfg(unix)]
    #[test]
    fn a_bare_command_is_found_in_path_and_a_path_is_taken_as_given() {
        let dir = tempfile::tempdir().unwrap();
        let program = executable(dir.path(), "jarvis-local-test");
        let path = dir.path().as_os_str();
        assert_eq!(
            resolve_with("jarvis-local-test", Some(path), None),
            Some(program.clone())
        );
        assert_eq!(
            resolve_with(program.to_str().unwrap(), None, None),
            Some(program)
        );
        assert_eq!(resolve_with("jarvis-missing-test", Some(path), None), None);
        assert_eq!(resolve_with("jarvis-local-test/", Some(path), None), None);
        assert_eq!(resolve_with("jarvis-local-test/.", Some(path), None), None);
    }

    #[cfg(unix)]
    #[test]
    fn a_file_without_the_execute_bit_is_not_a_program() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("jarvis-local-not-exec");
        std::fs::write(&file, "#!/bin/sh\n").unwrap();
        assert_eq!(
            resolve_with("jarvis-local-not-exec", Some(dir.path().as_os_str()), None),
            None
        );
    }

    #[cfg(windows)]
    #[test]
    fn pathext_finds_a_cmd_script_in_path() {
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("jarvis-local-test.CMD");
        std::fs::write(&program, "@echo off\r\n").unwrap();
        let path = dir.path().as_os_str();
        assert_eq!(
            resolve_with(
                "jarvis-local-test",
                Some(path),
                Some(OsStr::new(".EXE;.CMD"))
            ),
            Some(program)
        );
    }

    #[tokio::test]
    async fn the_child_environment_puts_the_programs_folder_first_in_path_and_adds_vault_values() {
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("server");
        let id = ConnectionId::new("c1");
        let name = ConnectionEnvName::new("NOTES_KEY").unwrap();
        let mut entries = HashMap::new();
        entries.insert(
            (id.clone(), ConnectionSecret::Environment(name.clone())),
            "s3cr3t".to_owned(),
        );
        let vault: Arc<dyn ConnectionVault> = Arc::new(StaticVault(entries));
        let vars = environment(&vault, &id, &[name], &program).await.unwrap();
        assert_eq!(
            get_env(&vars, OsStr::new("NOTES_KEY")),
            Some(OsStr::new("s3cr3t"))
        );
        let path = get_env(&vars, OsStr::new("PATH")).expect("PATH is set");
        let first = std::env::split_paths(path).next().expect("a first folder");
        let expected = std::path::absolute(dir.path()).unwrap();
        assert_eq!(first, expected);
        let inherited = inherited_names();
        for (key, _) in &vars {
            let allowed = same_name(key, OsStr::new("NOTES_KEY"))
                || inherited
                    .iter()
                    .any(|&name| same_name(key, OsStr::new(name)));
            assert!(allowed, "unexpected inherited variable: {key:?}");
        }
    }

    #[test]
    fn an_argument_that_windows_refuses_for_a_cmd_script_says_so() {
        let err = io::Error::from(io::ErrorKind::InvalidInput);
        let ConnectError::Failed { failure, detail } = start_failure(Path::new("npx.cmd"), &err)
        else {
            panic!("not a failure");
        };
        assert_eq!(failure, ConnectionFailure::ArgumentRefused);
        assert!(detail.contains(".cmd"), "{detail}");
    }

    #[test]
    fn the_inherited_list_follows_the_platform() {
        #[cfg(windows)]
        assert!(inherited_names().contains(&"SYSTEMROOT"));
        #[cfg(not(windows))]
        assert!(inherited_names().contains(&"HOME"));
        assert!(inherited_names().contains(&"PATH"));
    }
}
