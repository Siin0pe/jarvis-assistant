//! Jarvis Tauri shell: it assembles Jarvis ([`Jarvis`]) and runs
//! the HUD. The HUD's commands reach the service that owns them through one
//! Tauri command, `command`; the core's events reach it through
//! the feed it opens with `subscribe` ([`Feeds`]). It has two
//! windows, the main one and the reduced orb. Started with the
//! computer, it opens the orb alone. A second launch brings the first
//! one's window back and exits.

mod assembly;
mod autostart;
mod bridge;
mod builtin_plugins;
mod clock;
mod cpu;
mod feed;
mod folders;
mod gpu;
mod hud_windows;
mod launch;
mod plugin_windows;
mod presence;
mod restart;
mod routing;
mod shortcuts;
pub mod start_failure;
mod system_paths;
mod tray;
mod updates;

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Context as _;
use autostart::{AutostartService, login_item, started_hidden};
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
        // window back, then exits.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main(app);
        }))
        .manage(feeds)
        // The main window is created hidden and appears once its page has
        // loaded, never as WebView2's white background.
        .manage(hud_windows::Reveal::default())
        .on_page_load(|webview, payload| {
            if webview.label() == hud_windows::MAIN_WINDOW
                && payload.event() == tauri::webview::PageLoadEvent::Finished
                && webview.state::<hud_windows::Reveal>().loaded()
            {
                show_main(webview.app_handle());
            }
        })
        // The plugins' window pages, each in its sandboxed frame of the HUD
        // (`plugin_windows`). Read off the async threads: a page is a file.
        .register_asynchronous_uri_scheme_protocol(
            plugin_windows::SCHEME,
            |context, request, responder| {
                let windows = context
                    .app_handle()
                    .try_state::<bridge::Bridge>()
                    .map(|bridge| bridge.jarvis.plugin_windows().clone())
                    .unwrap_or_default();
                let path = request.uri().path().to_owned();
                tauri::async_runtime::spawn_blocking(move || {
                    responder.respond(plugin_windows::respond(&windows, &path));
                });
            },
        )
        .invoke_handler(tauri::generate_handler![
            bridge::command,
            bridge::subscribe,
            bridge::feed_ack
        ])
        // Opens a popup's links in the system's browser; the main
        // window's capability scopes it to http(s) away from this machine.
        // Without its page script, which would hand every `_blank` or
        // Ctrl-clicked link to the opener: the HUD opens only the links it
        // means to (`bridge/external.ts`).
        .plugin(
            tauri_plugin_opener::Builder::new()
                .open_js_links_on_click(false)
                .build(),
        )
        // The system's file picker: the HUD asks it for the GGUF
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

/// The voice over the system's devices and the data folder's models.
fn system_voice(data: &DataDir) -> SystemVoice {
    let models = data.models_dir();
    SystemVoice::new(
        &models,
        Arc::new(jarvis_models::ManifestVoiceModels::bundled(&models)),
    )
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

/// Jarvis's folders, opened by the system's file manager through the opener
/// plugin.
fn system_folders(app: &tauri::AppHandle, data: &DataDir) -> Arc<folders::FolderService> {
    let opener = app.clone();
    folders::FolderService::new(
        data.root().to_path_buf(),
        data.logs_dir(),
        data.models_dir(),
        Box::new(move |path: &str| {
            tauri_plugin_opener::OpenerExt::opener(&opener)
                .open_path(path, None::<&str>)
                .map_err(anyhow::Error::new)
        }),
    )
}

/// Starts the logs, assembles Jarvis, then runs the Tauri application with
/// it, and returns its exit code once Jarvis is quit (its icon's menu, or the
/// main window closed with no icon: closing it otherwise hides it), the model
/// server stopped and the last log lines written. The model starts in the
/// background: the window opens at once, the orb alone when the program was
/// given `--hidden`, as the system's start entry does.
///
/// Before anything else, this process hands over to the `x86-64-v3` build
/// when it sits beside this one and the processor runs its Pocket TTS int8
/// kernels faster (`launch`): no thread runs yet, so the handover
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
#[expect(
    clippy::too_many_lines,
    reason = "the application's start wiring, in one place"
)]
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
    let voice = system_voice(&data);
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

    let opening = prepare_windows(&mut context, &jarvis);
    let starting = Arc::clone(&jarvis);
    let app = builder(Feeds::new(jarvis.bus().clone(), Arc::clone(&jarvis) as _))
        .setup(move |app| {
            bind_updater(&updater, app.handle());
            start_display(app.handle(), &starting);
            hud_windows::fill_at_start(app.handle(), opening);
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
            // The model's `settings.set` changes the keys too.
            starting.orchestrator().bind_shortcuts(&shortcuts);
            // Jarvis's icon in the notification area: without
            // it, Jarvis still runs, its windows being the way back.
            let way_back = match tray::install(app.handle(), &starting, settings.language) {
                Ok(()) => hud_windows::WayBack::Tray,
                Err(err) => {
                    tracing::warn!(error = %err, "no icon in the notification area");
                    hud_windows::WayBack::None
                }
            };
            if app
                .state::<hud_windows::Reveal>()
                .decided(opening.main_window(way_back))
            {
                show_main(app.handle());
            }
            // The HUD's commands reach the core and the shortcuts through
            // this state.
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
            // a hidden window's page stops drawing.
            hud_windows::refresh(app.handle());
            app.manage(bridge::Bridge {
                jarvis: Arc::clone(&starting),
                folders: system_folders(app.handle(), &data),
                shortcuts,
                screens: hud_windows::display::ScreenService::new(app.handle()),
                presence,
                autostart: AutostartService::new(
                    login_item(app.env()),
                    starting.autostart_asked(),
                    starting.settings_store(),
                ),
            });
            follow_models_folder_restart(starting.bus().clone(), app.handle().clone());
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
    let tauri_env = app.env();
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
    relaunch_after_stop(&tauri_env);
    Ok(code)
}

/// Relaunches Jarvis once it has stopped, when the last command asked for a
/// restart that applies at the next start (ADR-0129, ADR-0128).
fn relaunch_after_stop(env: &tauri::Env) {
    if restart::requested() {
        tauri::process::restart(env);
    }
}

/// Watches `modelsFolder.state` and ends the application on `Restarting`,
/// so the new process starts after `stop` and the logs are flushed.
fn follow_models_folder_restart(bus: jarvis_core::EventBus, exit: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut events = bus.subscribe();
        loop {
            match events.recv().await {
                Ok(envelope) => {
                    if let jarvis_protocol::Event::ModelsFolderState { state } = envelope.event
                        && matches!(
                            state.moving,
                            jarvis_protocol::ModelsFolderMove::Restarting { .. }
                        )
                    {
                        restart::request();
                        exit.exit(0);
                        return;
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                Err(tokio::sync::broadcast::error::RecvError::Closed) => return,
            }
        }
    });
}

/// What this start opens, the windows of `context` prepared for it:
/// `--hidden` opens the orb alone, or no window while the first-launch
/// journey is open.
fn prepare_windows(context: &mut tauri::Context, jarvis: &Jarvis) -> hud_windows::Opening {
    let hidden = started_hidden(std::env::args_os().skip(1));
    let opening = hud_windows::Opening::of(hidden, jarvis.status().onboarding.as_ref());
    tracing::info!(?opening, "windows at start");
    opening.prepare(context.config_mut(), &jarvis.settings().display);
    opening
}

/// Gives the updater the application, which exists only once Tauri is built.
/// With the update key a release injects
/// the plugin is registered; without it there is none and `update.state` says
/// `unavailable` (ADR-0066).
fn bind_updater(updater: &TauriUpdater, app: &tauri::AppHandle) {
    if let Err(err) = updater.bind(app) {
        tracing::warn!(error = %err, "the updater could not start");
    }
}

/// Places the windows as the settings « Affichage » ask, then follows them.
fn start_display(app: &tauri::AppHandle, jarvis: &Jarvis) {
    // Subscribed before the settings are read: no change falls between.
    let events = jarvis.bus().subscribe();
    let core = Arc::clone(jarvis.orchestrator());
    hud_windows::display::start(app, move || core.settings().display, events);
}

/// Brings the main window back: what a second launch of Jarvis does before
/// it exits, and what a start with no visible window does.
fn show_main(app: &tauri::AppHandle) {
    hud_windows::restore(
        app.get_webview_window(hud_windows::MAIN_WINDOW).as_ref(),
        app.get_webview_window(hud_windows::ORB_WINDOW).as_ref(),
        hud_windows::display::mode(app),
    );
}

/// Keys the system accepted for a shortcut reach the core's settings
/// (`settings.get`): the shell owns the shortcuts, the core the
/// settings.
fn settings_follow(orchestrator: Arc<jarvis_core::Orchestrator>) -> shortcuts::KeysChanged {
    Arc::new(move |action, keys| orchestrator.shortcut_changed(action, keys))
}
