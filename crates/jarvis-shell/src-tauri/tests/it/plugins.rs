//! The build's plugins in Jarvis as the shell assembles it, with
//! the test plugin `jarvis-echo` started as a real child process from a
//! folder holding its real manifest: it is listed, enabled and disabled
//! through [`Jarvis::handle`], the function behind the HUD's `command`, the
//! model calls its tool, and the user's choice survives a restart.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code: a failed unwrap is a failed test"
)]

use crate::support::{fake_llama, shell};

use std::fs;
use std::path::Path;
use std::sync::Arc;

use fake_llama::FakeLlama;
use jarvis_plugins::StdioLauncher;
use jarvis_protocol::{
    Command, CommandOutcome, Event, ModelHealth, PluginId, PluginState, ToolContent,
};
use jarvis_shell_lib::{Jarvis, PluginSources};
use shell::{Setup, assemble_plugins, setup, until, until_health};

const ECHO: &str = "jarvis.echo";

/// A plugins' folder holding `jarvis-echo`'s manifest, and a programs' folder
/// holding its program, linked from the built example.
struct Installed {
    _temp: tempfile::TempDir,
    sources: PluginSources,
}

fn install() -> Installed {
    // The examples are in `target/<profile>/examples`; how deep the test's
    // own binary is under `target/<profile>` depends on Cargo's layout.
    let name = format!("echo_plugin{}", std::env::consts::EXE_SUFFIX);
    let test = std::env::current_exe().unwrap();
    let built = test
        .ancestors()
        .map(|dir| dir.join("examples").join(&name))
        .find(|path| path.is_file())
        .unwrap_or_else(|| panic!("{name} not built above {}", test.display()));
    // Beside the build, so that a hard link works: writing a copy and running
    // it at once can fail as « text file busy ».
    let temp = tempfile::tempdir_in(built.parent().unwrap()).unwrap();
    let programs = temp.path().join("bin");
    let folder = temp.path().join("plugins").join("echo");
    fs::create_dir_all(&programs).unwrap();
    fs::create_dir_all(&folder).unwrap();
    let program = programs.join(format!("jarvis-echo{}", std::env::consts::EXE_SUFFIX));
    fs::hard_link(&built, program).unwrap();
    let manifest =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../plugins/echo/jarvis-plugin.toml");
    fs::copy(manifest, folder.join("jarvis-plugin.toml")).unwrap();
    Installed {
        sources: PluginSources {
            manifests: Some(temp.path().join("plugins")),
            programs,
            launcher: Arc::new(StdioLauncher),
        },
        _temp: temp,
    }
}

fn assembled(setup: &Setup, installed: &Installed) -> Jarvis {
    assemble_plugins(setup, FakeLlama::default(), &installed.sources).unwrap()
}

async fn handle(jarvis: &Jarvis, command: Command) -> CommandOutcome {
    jarvis.handle(command).await.expect("the core handles it")
}

/// The state `plugin.list` gives for the one plugin.
async fn listed(jarvis: &Jarvis) -> PluginState {
    match handle(jarvis, Command::PluginList).await {
        CommandOutcome::Plugins { plugins } => {
            assert_eq!(plugins.len(), 1, "{plugins:?}");
            assert_eq!(plugins[0].manifest.plugin.id.as_str(), ECHO);
            plugins[0].state.clone()
        }
        other => panic!("not a list: {other:?}"),
    }
}

fn running(event: &Event) -> Option<()> {
    matches!(
        event,
        Event::PluginState {
            state: PluginState::Running,
            ..
        }
    )
    .then_some(())
}

#[tokio::test]
async fn a_plugin_enabled_from_the_hud_runs_the_models_call_and_stays_enabled() {
    let setup = setup();
    let installed = install();
    let jarvis = assembled(&setup, &installed);
    let mut events = jarvis.bus().subscribe();
    jarvis.start().await.unwrap();
    until_health(&mut events, &ModelHealth::Ready).await;
    // Its manifest says `defaultEnabled = false`.
    assert_eq!(listed(&jarvis).await, PluginState::Disabled);

    let mut events = jarvis.bus().subscribe();
    let enable = Command::PluginEnable {
        plugin_id: PluginId::new(ECHO),
    };
    assert_eq!(handle(&jarvis, enable).await, CommandOutcome::Accepted);
    until(&mut events, running).await;

    let submit = Command::typed("Perroquet".to_owned());
    let outcome = handle(&jarvis, submit).await;
    assert!(
        matches!(outcome, CommandOutcome::TurnStarted { .. }),
        "{outcome:?}"
    );
    let content = until(&mut events, |event| match event {
        Event::ToolResult { result, .. } => Some(result.content.clone()),
        _ => None,
    })
    .await;
    assert!(
        matches!(&content[..], [ToolContent::Text { text }] if text == "coco"),
        "{content:?}"
    );
    jarvis.stop().await;

    // The next start takes the recorded choice, not the manifest's.
    let restarted = assembled(&setup, &installed);
    let mut events = restarted.bus().subscribe();
    restarted.start().await.unwrap();
    until(&mut events, running).await;
    let disable = Command::PluginDisable {
        plugin_id: PluginId::new(ECHO),
    };
    assert_eq!(handle(&restarted, disable).await, CommandOutcome::Accepted);
    assert_eq!(listed(&restarted).await, PluginState::Disabled);
    restarted.stop().await;
    let config = fs::read_to_string(setup.data.config_file()).unwrap();
    assert!(config.contains("\"jarvis.echo\" = false"), "{config}");
}

#[tokio::test]
async fn the_test_plugins_declared_account_is_listed_for_connexions() {
    let setup = setup();
    let installed = install();
    let jarvis = assembled(&setup, &installed);

    let CommandOutcome::Accounts { accounts } = handle(&jarvis, Command::AccountList).await else {
        panic!("account.list does not answer accounts");
    };
    assert_eq!(accounts.len(), 1, "{accounts:?}");
    assert_eq!(accounts[0].plugin_id.as_str(), ECHO);
    assert_eq!(accounts[0].account_id.as_str(), "echo");
    assert_eq!(accounts[0].scopes, ["echo.read"]);
    assert_eq!(accounts[0].state, jarvis_protocol::AccountState::Unlinked);
}

#[tokio::test]
async fn a_broken_plugin_is_left_out_and_told_while_jarvis_starts() {
    let setup = setup();
    let installed = install();
    let broken = installed.sources.manifests.clone().unwrap().join("broken");
    fs::create_dir_all(&broken).unwrap();
    fs::write(broken.join("jarvis-plugin.toml"), "[plugin]\n").unwrap();

    let jarvis = assembled(&setup, &installed);

    assert_eq!(listed(&jarvis).await, PluginState::Disabled);
    let notices = jarvis.status().notices;
    assert!(
        notices.iter().any(|n| n.text.contains("broken")),
        "{notices:?}"
    );
}
