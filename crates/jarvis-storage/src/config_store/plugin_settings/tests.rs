//! The plugins' settings in `config.toml` and the credential store.

use std::collections::BTreeMap;

use jarvis_protocol::{
    Localized, PluginId, PluginStore, SecretValues, SettingDecl, SettingKind, SettingValue,
};

use crate::config::Config;
use crate::config_store::ConfigStore;
use crate::secrets::Secrets;

fn decl(key: &str, kind: SettingKind) -> SettingDecl {
    SettingDecl {
        key: key.to_owned(),
        label: Localized {
            en: key.to_owned(),
            fr: key.to_owned(),
        },
        kind,
        options: Vec::new(),
        default: None,
        required: false,
    }
}

fn decls() -> Vec<SettingDecl> {
    vec![
        decl("caldav-url", SettingKind::Text),
        decl("caldav-password", SettingKind::Secret),
        decl("lead", SettingKind::Number),
    ]
}

fn agenda() -> PluginId {
    PluginId::new("jarvis.agenda")
}

fn values(pairs: &[(&str, Option<SettingValue>)]) -> BTreeMap<String, Option<SettingValue>> {
    pairs
        .iter()
        .map(|(key, value)| ((*key).to_owned(), value.clone()))
        .collect()
}

#[test]
fn plain_values_go_to_the_file_and_a_secret_only_to_the_credential_store() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(&path, "# mine\n").unwrap();
    let secrets = Secrets::in_memory();
    let store = ConfigStore::new(&path).with_secrets(secrets.clone());

    store
        .save_settings(
            &agenda(),
            &decls(),
            &values(&[
                (
                    "caldav-url",
                    Some(SettingValue::Text("https://dav.example/cal/".into())),
                ),
                (
                    "caldav-password",
                    Some(SettingValue::Text("hunter2".into())),
                ),
                ("lead", Some(SettingValue::Number(5))),
            ]),
        )
        .unwrap();

    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("# mine"), "{text}");
    assert!(!text.contains("hunter2"), "{text}");
    assert!(!text.contains("caldav-password"), "{text}");
    assert_eq!(
        secrets
            .get("jarvis.agenda/caldav-password")
            .unwrap()
            .as_deref(),
        Some("hunter2")
    );
    assert_eq!(
        Config::load(&path).unwrap().plugin_settings[&agenda()]["lead"],
        SettingValue::Number(5)
    );

    let screen = store
        .settings(&agenda(), &decls(), SecretValues::Skipped)
        .unwrap();
    assert_eq!(screen.secrets_set, ["caldav-password"]);
    assert!(!screen.values.contains_key("caldav-password"));
    assert_eq!(screen.values.len(), 2);

    let start = store
        .settings(&agenda(), &decls(), SecretValues::Read)
        .unwrap();
    assert_eq!(
        start.values["caldav-password"],
        SettingValue::Text("hunter2".into())
    );
}

#[test]
fn none_removes_a_value_and_a_secret() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    let secrets = Secrets::in_memory();
    let store = ConfigStore::new(&path).with_secrets(secrets.clone());
    let set = values(&[
        ("caldav-url", Some(SettingValue::Text("https://a/".into()))),
        ("caldav-password", Some(SettingValue::Text("x".into()))),
    ]);
    store.save_settings(&agenda(), &decls(), &set).unwrap();

    store
        .save_settings(
            &agenda(),
            &decls(),
            &values(&[("caldav-url", None), ("caldav-password", None)]),
        )
        .unwrap();

    let read = store
        .settings(&agenda(), &decls(), SecretValues::Read)
        .unwrap();
    assert!(read.values.is_empty(), "{read:?}");
    assert_eq!(read.secrets_set, Vec::<String>::new());
    assert_eq!(secrets.get("jarvis.agenda/caldav-password").unwrap(), None);
}

#[test]
fn a_secret_without_a_credential_store_is_refused_never_written_to_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    let store = ConfigStore::new(&path);

    let saved = store.save_settings(
        &agenda(),
        &decls(),
        &values(&[("caldav-password", Some(SettingValue::Text("x".into())))]),
    );

    assert!(saved.is_err());
    assert!(!path.exists() || !std::fs::read_to_string(&path).unwrap().contains('x'));
    assert!(
        store
            .settings(&agenda(), &decls(), SecretValues::Skipped)
            .is_err(),
        "a secret Jarvis cannot read is an error, not an empty value"
    );
}

#[test]
fn a_recorded_value_of_the_wrong_kind_is_an_error() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.toml");
    std::fs::write(
        &path,
        "[pluginSettings.\"jarvis.agenda\"]\nlead = \"soon\"\n",
    )
    .unwrap();
    let store = ConfigStore::new(&path).with_secrets(Secrets::in_memory());

    assert!(
        store
            .settings(&agenda(), &decls(), SecretValues::Skipped)
            .is_err()
    );
}
