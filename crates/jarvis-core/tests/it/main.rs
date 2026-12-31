//! The integration tests of `jarvis-core`, in one binary: one module per
//! file of this folder, so Cargo links the crate's tests once. A new file is
//! declared here.

#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

mod agent_action;
mod agent_attached;
mod agent_awaited;
mod agent_between_tools;
mod agent_cancel;
mod agent_claims;
mod agent_connections;
mod agent_context;
mod agent_cut_answer;
mod agent_ids;
mod agent_leak;
mod agent_link_account;
mod agent_long_file;
mod agent_long_file_lines;
mod agent_loop;
mod agent_mail_claims;
mod agent_many_tools;
mod agent_on_image;
mod agent_parallel_reads;
mod agent_quiet;
mod agent_read_only_claims;
mod agent_refused;
mod agent_repeat;
mod agent_said;
mod agent_skills;
mod agent_slow;
mod agent_written;
mod context_size;
mod first_launch_recognition;
mod first_word;
mod history;
mod history_changes;
mod home_line;
mod hud_journey;
mod language_model;
mod launch_settings;
mod listen_follow_up;
mod listen_partial;
mod listen_rest;
mod listen_rest_race;
mod listen_timers;
mod listen_wake;
mod listen_window_end;
mod listening_models;
mod machine;
mod memory;
mod memory_tool;
mod model_install;
mod models_folder;
mod models_folder_cleanup;
mod onboarding;
mod onboarding_folder;
mod orchestrator;
mod orchestrator_attached;
mod orchestrator_awaited;
mod orchestrator_awaits_user;
mod orchestrator_between;
mod orchestrator_card_by_voice;
mod orchestrator_card_refused_by_voice;
mod orchestrator_commands;
mod orchestrator_continuation;
mod orchestrator_direct;
mod orchestrator_direct_switches;
mod orchestrator_judge;
mod orchestrator_listen;
mod orchestrator_listen_timers;
mod orchestrator_microphone;
mod orchestrator_non_blocking_stop;
mod orchestrator_push_to_talk;
mod orchestrator_question_heard;
mod orchestrator_quiet;
mod orchestrator_settings;
mod orchestrator_stop;
mod orchestrator_stop_heard;
mod orchestrator_tool_names;
mod orchestrator_tool_run;
mod orchestrator_turn_ending;
mod orchestrator_voice;
mod orchestrator_voice_flow;
mod orchestrator_voice_held;
mod orchestrator_voice_output;
mod orchestrator_voice_sentence;
mod orchestrator_voices;
mod orchestrator_wait;
mod orchestrator_wake_cut;
mod permissions;
mod permissions_always;
mod permissions_concurrency;
mod permissions_connections;
mod permissions_drive_objects;
mod permissions_folder_deletion;
mod permissions_installation;
mod permissions_link_account;
mod permissions_load;
mod permissions_parents;
mod permissions_spoken;
mod permissions_undeclared;
mod permissions_unseen;
mod plugin_accounts;
mod plugin_relaunch;
mod plugin_requirements;
mod plugin_restarts;
mod plugin_settings;
mod plugins;
mod profile_add;
mod profile_adoption;
mod profile_install;
mod profiles;
mod receipts;
mod recognition_choice;
mod refused_call;
mod sessions;
mod settings_card;
mod settings_tool;
mod settings_tool_timing;
mod status;
mod support;
mod telemetry;
mod tool_duration;
mod turn_logs;
mod turn_speech_pacing;
mod upcoming_calendar;
mod update;

/// A file of this folder left out of the list above would never run, and a
/// file or a folder with a `main.rs` beside it would be linked on its own.
#[test]
fn every_test_file_is_a_module_of_this_binary() {
    let rust_files = |folder: &Path| -> BTreeSet<String> {
        fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|extension| extension == "rs"))
            .map(|path| path.file_stem().unwrap().to_string_lossy().into_owned())
            .collect()
    };
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let declared: BTreeSet<String> = include_str!("main.rs")
        .lines()
        .filter_map(|line| line.strip_prefix("mod ")?.strip_suffix(';'))
        .chain(["main"])
        .map(str::to_owned)
        .collect();

    assert_eq!(rust_files(&tests.join("it")), declared);
    assert_eq!(rust_files(&tests), BTreeSet::new());
    let folder_binaries: Vec<_> = fs::read_dir(&tests)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.join("main.rs").is_file())
        .collect();
    assert_eq!(folder_binaries, [tests.join("it")]);
}
