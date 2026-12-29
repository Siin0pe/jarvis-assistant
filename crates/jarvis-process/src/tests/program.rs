//! `Program`'s `Debug`: its environment's values may hold a key or a plugin's
//! secret setting, so they are never shown; its path, arguments and variable
//! names are.

use std::ffi::OsString;

use crate::Program;

#[test]
fn debug_hides_the_environment_values() {
    let mut program = Program::new("server");
    program.env.push(("KEY".into(), "secret".into()));
    let shown = format!("{program:?}");
    assert!(shown.contains("KEY"), "{shown}");
    assert!(!shown.contains("secret"), "{shown}");
}

#[test]
fn debug_hides_every_environment_value_not_only_the_first() {
    let mut program = Program::new("server");
    program.env = vec![
        (OsString::from("FIRST"), OsString::from("a-secret")),
        (OsString::from("SECOND"), OsString::from("another-secret")),
    ];
    let shown = format!("{program:?}");
    assert!(shown.contains("FIRST"), "{shown}");
    assert!(shown.contains("SECOND"), "{shown}");
    assert!(!shown.contains("a-secret"), "{shown}");
    assert!(!shown.contains("another-secret"), "{shown}");
}

#[test]
fn debug_shows_the_path_and_the_arguments() {
    let mut program = Program::new("/usr/bin/server");
    program.args = vec![OsString::from("--port"), OsString::from("8080")];
    let shown = format!("{program:?}");
    assert!(shown.contains("/usr/bin/server"), "{shown}");
    assert!(shown.contains("--port"), "{shown}");
    assert!(shown.contains("8080"), "{shown}");
}

#[test]
fn a_new_program_has_no_argument_and_no_added_variable() {
    let program = Program::new("server");
    assert_eq!(program.path, std::path::PathBuf::from("server"));
    assert!(program.args.is_empty(), "{:?}", program.args);
    assert!(program.env.is_empty(), "{:?}", program.env);
    assert!(format!("{program:?}").contains("Inherited"));
}

#[test]
fn debug_shows_the_environment_mode() {
    let mut program = Program::new("server");
    program.environment = crate::Environment::Explicit;
    assert!(format!("{program:?}").contains("Explicit"));
}
