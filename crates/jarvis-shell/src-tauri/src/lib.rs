//! Jarvis Tauri shell: it assembles Jarvis ([`Jarvis`], JAR-62) and runs
//! the HUD. The HUD's commands reach the service that owns them through one
//! Tauri command, `command` (JAR-138); the core's events reach it through
//! the feed it opens with `subscribe` ([`Feeds`], JAR-137). It has two
//! windows, the main one and the reduced orb (JAR-136). Started with the
//! computer, it opens neither (JAR-189). A second launch brings the first
//! one's window back and exits (JAR-196).

mod assembly;
mod autostart;
mod bridge;
mod builtin_plugins;
mod clock;
mod cpu;
mod feed;
mod gpu;
mod hud_windows;
mod launch;
mod presence;
mod routing;
mod shortcuts;
mod start_failure;
mod system_paths;
mod tray;
mod updates;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::Context as _;
use autostart::{AutostartService, LoginItem, SystemLoginItem, started_hidden};
use jarvis_model::SystemLauncher;
use jarvis_models::{Manifest, ModelsFolder};
use jarvis_plugins::StdioLauncher;
use jarvis_storage::{DataDir, LOG_FILES_KEPT, LogFiles};
use jarvis_voice::SystemVoice;
use tauri::{Env, Manager};

pub use assembly::{Jarvis, LLAMA_SERVER_ENV, llama_server_program};
pub use builtin_plugins::PluginSources;
pub use feed::{CoreState, FeedSink, Feeds, SinkClosed, Snapshots};
pub use presence::HudPresence;
pub use shortcuts::ShortcutService;
pub use start_failure::show_start_failure;
pub use updates::{NoUpdater, TauriUpdater};

/// The Tauri application with the HUD's Tauri commands and its event
/// feeds, `feeds`, before any setup: [`run`] adds Jarvis's, and a
/// development example its test bus.
#[must_use]
pub fn builder(feeds: Feeds) -> tauri::Builder<tauri::Wry> {
    tauri::Builder::default()
        // First among the plugins: a second launch must be detected before
        // the application sets anything up; it only brings this instance's
        // window back, then exits (JAR-196).
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main(app);
        }))
        .manage(feeds)
        .invoke_handler(tauri::generate_handler![
            bridge::command,
            bridge::subscribe,
            bridge::feed_ack
        ])
        // Opens a popup's links in the system's browser (JAR-161); the main
        // window's capability scopes it to http(s) away from this machine.
        // Without its page script, which would hand every `_blank` or
        // Ctrl-clicked link to the opener: the HUD opens only the links it
        // means to (`bridge/external.ts`).
        .plugin(
            tauri_plugin_opener::Builder::new()
                .open_js_links_on_click(false)
                .build(),
        )
        // The system's file picker (JAR-265): the HUD asks it for the GGUF
        // file the user brings, then sends that path to the core.
        .plugin(tauri_plugin_dialog::init())
        .on_window_event(|window, event| {
            if matches!(event, tauri::WindowEvent::Destroyed)
                && let Some(feeds) = window.try_state::<Feeds>()
            {
                feeds.close(window.label());
            }
            hud_windows::on_event(window, event);
        })
}

/// Tauri's resources folder: beside the executable on Windows,
/// `../Resources` in a macOS bundle.
fn resources_dir(package: &tauri::PackageInfo) -> Option<PathBuf> {
    tauri::utils::platform::resource_dir(package, &Env::default())
        .inspect_err(|err| tracing::warn!(error = %err, "no resources folder"))
        .ok()
}

/// The voice over the system's devices and the data folder's models. The
/// resources folder may hold the ONNX Runtime the wake word loads (JAR-178).
fn system_voice(data: &DataDir, resources: Option<&Path>) -> SystemVoice {
    let voice = SystemVoice::new(data.models_dir()).with_wakeword_dir(data.wakeword_dir());
    match resources {
        Some(resources) => voice.with_runtime_dir(resources.to_path_buf()),
        None => voice,
    }
}

/// The build's plugins: their folders in the resources, their servers'
/// programs beside the executable (ADR-0060).
fn system_plugins(resources: Option<PathBuf>) -> anyhow::Result<PluginSources> {
    Ok(PluginSources {
        manifests: builtin_plugins::manifests_folder(
            tauri::is_dev(),
            std::env::var_os(builtin_plugins::PLUGINS_DIR_ENV),
            resources,
        ),
        programs: assembly::exe_dir()?,
        launcher: Arc::new(StdioLauncher),
    })
}

/// Starts the logs, assembles Jarvis, then runs the Tauri application with
/// it, and returns its exit code once Jarvis is quit (its icon's menu, or the
/// main window closed with no icon: closing it otherwise hides it), the model
/// server stopped and the last log lines written. The model starts in the
/// background: the window opens at once, unless the program was given
/// `--hidden`, as the system's start entry does (JAR-189).
///
/// Before anything else, this process hands over to the `x86-64-v3` build
/// when it sits beside this one and the processor runs its Pocket TTS int8
/// kernels faster (`launch`, JAR-179): no thread runs yet, so the handover
/// costs nothing and a machine with AVX but no AVX2 keeps this build.
///
/// Once the logs are started, an error of the start is logged, and so is a
/// panic of any thread. The caller shows the returned error to the user
/// with [`show_start_failure`].
///
/// # Errors
///
/// Returns an error when the data folder cannot be found, when the logs
/// cannot be written (folder, file, or an unreadable `RUST_LOG`), when a
/// service Jarvis needs is missing (the message names it, see [`Jarvis`]),
/// or when Tauri cannot build the application.
///
/// # Panics
///
/// Tauri creates the windows of its configuration and their webview in
/// `run_return`, and panics when it cannot (`Failed to setup app`). The
/// panic is logged, then unwinds out of this function.
pub fn run() -> anyhow::Result<i32> {
    let handover_failure = launch::relaunch_if_faster();
    let data = DataDir::resolve()?;
    let files = LogFiles::new(data.logs_dir(), LOG_FILES_KEPT)?;
    let logs = jarvis_storage::logs::init(&files)?;
    if let Some(failure) = handover_failure {
        tracing::warn!(%failure, "this build goes on, the voice in f32");
    }
    jarvis_storage::logs::log_panics();
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "jarvis started");

    let mut context = tauri::generate_context!();
    let resources = resources_dir(context.package_info());
    let voice = system_voice(&data, resources.as_deref());
    let plugins = system_plugins(resources)?;

    let updater = Arc::new(TauriUpdater::new());
    let jarvis = Arc::new(
        Jarvis::assemble(
            &data,
            &llama_server_program()?,
            Arc::new(SystemLauncher),
            Arc::new(voice),
            Arc::new(ModelsFolder::new(
                Manifest::bundled().context("models.lock")?,
                data.models_dir(),
            )),
            &plugins,
            Arc::clone(&updater) as _,
        )
        .inspect_err(|err| tracing::error!(error = %format!("{err:#}"), "jarvis cannot start"))?,
    );

    let hidden = hide_windows_if_asked(&mut context);
    let starting = Arc::clone(&jarvis);
    let app = builder(Feeds::new(jarvis.bus().clone(), Arc::clone(&jarvis) as _))
        .setup(move |app| {
            bind_updater(&updater, app.handle());
            hud_windows::place_orb(app.handle());
            // `tauri.conf.json` fills the screen elsewhere (`hud_windows`).
            #[cfg(target_os = "macos")]
            if !hidden && let Some(main) = app.get_webview_window(hud_windows::MAIN_WINDOW) {
                hud_windows::try_fill_screen(&main);
            }
            let settings = starting.settings();
            let shortcuts = shortcuts::ShortcutService::start(
                || shortcuts::PluginKeys::open(app.handle()),
                &settings.shortcuts,
                settings.language,
                shortcuts::to_core(Arc::clone(starting.orchestrator()), "shortcut"),
                starting.settings_store(),
                settings_follow(Arc::clone(starting.orchestrator())),
                starting.bus().clone(),
            );
            // The model's `settings.set` changes the keys too (JAR-192).
            starting.orchestrator().bind_shortcuts(&shortcuts);
            // Jarvis's icon in the notification area (JAR-186): without
            // it, Jarvis still runs, its windows being the way back.
            let way_back = match tray::install(app.handle(), &starting, settings.language) {
                Ok(()) => hud_windows::WayBack::Tray,
                Err(err) => {
                    tracing::warn!(error = %err, "no icon in the notification area");
                    hud_windows::WayBack::None
                }
            };
            if hud_windows::must_show(hidden, way_back) {
                show_main(app.handle());
            }
            // The HUD's commands reach the core and the shortcuts through
            // this state (JAR-138).
            let presence = Arc::new(HudPresence::new());
            // The telemetry and the sound levels follow what is seen of the
            // windows (§ 6.7); the task ends with `presence`.
            let (seen, core) = (presence.subscribe(), Arc::clone(&starting));
            tauri::async_runtime::spawn(async move {
                presence::tell_core(seen, core.as_ref()).await;
            });
            // The window events read it too (`hud_windows`).
            app.manage(Arc::clone(&presence));
            // A window made hidden is not seen, whatever its page says, and
            // a hidden window's page stops drawing (the orb starts hidden,
            // JAR-196).
            hud_windows::refresh(app.handle());
            app.manage(bridge::Bridge {
                jarvis: Arc::clone(&starting),
                shortcuts,
                presence,
                autostart: AutostartService::new(
                    login_item(app.env()),
                    starting.autostart_asked(),
                    starting.settings_store(),
                ),
            });
            tauri::async_runtime::spawn(async move {
                if let Err(err) = starting.start().await {
                    tracing::error!(error = %format!("{err:#}"), "the model did not start");
                }
            });
            Ok(())
        })
        .build(context)
        .inspect_err(|err| tracing::error!(error = %err, "tauri failed to start"))?;
    // `run_return`, not `run`: `run` exits the process itself, before the
    // log writer could write its last lines.
    let code = app.run_return(|app, event| {
        if matches!(event, tauri::RunEvent::Exit)
            && let Some(feeds) = app.try_state::<Feeds>()
        {
            feeds.close_all();
        }
    });
    tauri::async_runtime::block_on(jarvis.stop());
    tracing::info!(code, "jarvis stopped");
    drop(logs);
    Ok(code)
}

/// Whether Jarvis was started with no window (`--hidden`), the windows of
/// `context` made hidden then.
fn hide_windows_if_asked(context: &mut tauri::Context) -> bool {
    let hidden = started_hidden(std::env::args_os().skip(1));
    if hidden {
        tracing::info!("started with no window");
        hud_windows::open_hidden(context.config_mut());
    }
    hidden
}

/// Gives the updater the application, which exists only once Tauri is built.
/// With the update key a release injects
/// the plugin is registered; without it there is none and `update.state` says
/// `unavailable` (JAR-36, ADR-0066).
fn bind_updater(updater: &TauriUpdater, app: &tauri::AppHandle) {
    if let Err(err) = updater.bind(app) {
        tracing::warn!(error = %err, "the updater could not start");
    }
}

/// Brings the main window back: what a second launch of Jarvis does before
/// it exits (JAR-196), and what a start with no visible window does.
fn show_main(app: &tauri::AppHandle) {
    hud_windows::restore(
        app.get_webview_window(hud_windows::MAIN_WINDOW).as_ref(),
        app.get_webview_window(hud_windows::ORB_WINDOW).as_ref(),
    );
}

/// The system's entry that starts Jarvis with the computer; `None` in a
/// development build, whose pages come from the dev server, or when the
/// entry cannot be prepared.
fn login_item(env: Env) -> Option<Box<dyn LoginItem>> {
    if tauri::is_dev() {
        return None;
    }
    #[cfg(target_os = "linux")]
    let appimage = env.appimage;
    #[cfg(not(target_os = "linux"))]
    let appimage = {
        drop(env);
        None
    };
    match SystemLoginItem::open(appimage) {
        Ok(item) => Some(Box::new(item)),
        Err(err) => {
            tracing::warn!(error = %format!("{err:#}"), "no start with the computer");
            None
        }
    }
}

/// Keys the system accepted for a shortcut reach the core's settings
/// (`settings.get`, JAR-149): the shell owns the shortcuts, the core the
/// settings.
fn settings_follow(orchestrator: Arc<jarvis_core::Orchestrator>) -> shortcuts::KeysChanged {
    Arc::new(move |action, keys| orchestrator.shortcut_changed(action, keys))
}
