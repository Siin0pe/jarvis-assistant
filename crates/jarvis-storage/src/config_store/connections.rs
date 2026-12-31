//! The connections the user added (ADR-0102, ADR-0181): their name and
//! address or program under `[connections."<id>"]` of `config.toml`, their
//! tokens and local environment values in the system credential store under
//! `mcp:<id>/oauth` and `mcp:<id>/env/<name>`, never in the file.

use jarvis_protocol::{
    Connection, ConnectionArgument, ConnectionEnvName, ConnectionId, ConnectionSecret,
    ConnectionStore, ConnectionVault, StoreError,
};
use toml_edit::{Item, Table};

use super::ConfigStore;
use crate::config::Config;
use crate::config::edit::table_in;
use crate::secrets::Secrets;

/// The table of `config.toml` that holds the connections.
const TABLE: &str = "connections";

/// The owner of `id` in the credential store: a plugin account's own key
/// (`plugin:...`), else the owner of a connection's tools, which no plugin
/// id can be.
fn owner(id: &ConnectionId) -> String {
    if id.as_str().starts_with("plugin:") {
        id.as_str().to_owned()
    } else {
        id.owner().as_str().to_owned()
    }
}

/// The name of a connection's secret in the credential store: under its
/// owner, `/oauth` for its sign-in and `/env/<name>` for a local variable.
fn secret_name(id: &ConnectionId, secret: &ConnectionSecret) -> String {
    match secret {
        ConnectionSecret::OAuth => format!("{}/oauth", owner(id)),
        ConnectionSecret::OAuthPart { generation, index } => {
            format!("{}/oauth/{generation}/{index}", owner(id))
        }
        ConnectionSecret::Environment(name) => {
            format!("{}/env/{}", owner(id), name.as_str())
        }
    }
}

/// A list of strings in `config.toml`.
fn string_array<'a>(values: impl IntoIterator<Item = &'a str>) -> Item {
    let array: toml_edit::Array = values.into_iter().map(toml_edit::Value::from).collect();
    Item::Value(toml_edit::Value::Array(array))
}

/// The credential store, or why the tokens cannot be kept.
fn store(config: &ConfigStore, error: fn(String) -> StoreError) -> Result<&Secrets, StoreError> {
    config
        .secrets
        .as_ref()
        .ok_or_else(|| error("the system has no credential store for the tokens".to_owned()))
}

impl ConnectionStore for ConfigStore {
    fn connections(&self) -> Result<Vec<Connection>, StoreError> {
        let file = Config::load(&self.path).map_err(|err| StoreError::Read(err.to_string()))?;
        file.connections
            .into_iter()
            .map(|(id, saved)| {
                saved
                    .into_connection(id)
                    .map_err(|err| StoreError::Read(err.to_string()))
            })
            .collect()
    }

    fn save_connection(&self, connection: &Connection) -> Result<(), StoreError> {
        self.record(|document, _| {
            let Some(connections) =
                table_in(document.as_item_mut(), TABLE).and_then(Item::as_table_like_mut)
            else {
                return;
            };
            let mut table = Table::new();
            match connection {
                Connection::Online {
                    id,
                    name,
                    url,
                    publisher,
                } => {
                    table.insert("name", toml_edit::value(name.as_str()));
                    table.insert("url", toml_edit::value(url.as_str()));
                    if let Some(publisher) = publisher {
                        table.insert("publisher", toml_edit::value(publisher.as_str()));
                    }
                    connections.insert(id.as_str(), Item::Table(table));
                }
                Connection::Local {
                    id,
                    name,
                    command,
                    args,
                    env,
                } => {
                    table.insert("name", toml_edit::value(name.as_str()));
                    table.insert("command", toml_edit::value(command.as_str()));
                    let args = args.iter().map(ConnectionArgument::as_str);
                    let env = env.iter().map(ConnectionEnvName::as_str);
                    table.insert("args", string_array(args));
                    table.insert("env", string_array(env));
                    connections.insert(id.as_str(), Item::Table(table));
                }
            }
        })
    }

    fn remove_connection(&self, id: &ConnectionId) -> Result<(), StoreError> {
        self.record(|document, _| {
            if let Some(connections) = document.get_mut(TABLE).and_then(Item::as_table_like_mut) {
                connections.remove(id.as_str());
            }
        })
    }
}

impl ConnectionVault for ConfigStore {
    fn load(
        &self,
        id: &ConnectionId,
        secret: &ConnectionSecret,
    ) -> Result<Option<String>, StoreError> {
        store(self, StoreError::Read)?
            .get(&secret_name(id, secret))
            .map_err(|err| StoreError::Read(err.to_string()))
    }

    fn save(
        &self,
        id: &ConnectionId,
        secret: &ConnectionSecret,
        value: &str,
    ) -> Result<(), StoreError> {
        store(self, StoreError::Write)?
            .set(&secret_name(id, secret), value)
            .map_err(|err| StoreError::Write(err.to_string()))
    }

    fn clear(&self, id: &ConnectionId, secret: &ConnectionSecret) -> Result<(), StoreError> {
        // No credential store holds no secrets: nothing to clear.
        let Some(secrets) = self.secrets.as_ref() else {
            return Ok(());
        };
        secrets
            .delete(&secret_name(id, secret))
            .map(|_existed| ())
            .map_err(|err| StoreError::Write(err.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use jarvis_protocol::{ConnectionCommand, ConnectionText, ConnectionUrl};

    use super::{
        ConfigStore, Connection, ConnectionArgument, ConnectionEnvName, ConnectionId,
        ConnectionSecret, ConnectionStore, ConnectionVault, Secrets, secret_name,
    };
    use crate::config_store::test_files::write;

    fn agenda(id: &str) -> Connection {
        Connection::Online {
            id: ConnectionId::new(id),
            name: ConnectionText::new("Agenda").unwrap(),
            url: ConnectionUrl::parse("https://mcp.example.com/agenda").unwrap(),
            publisher: Some(ConnectionText::new("Example").unwrap()),
        }
    }

    fn notes(id: &str) -> Connection {
        Connection::local(
            ConnectionId::new(id),
            ConnectionText::new("Notes").unwrap(),
            ConnectionCommand::new("npx").unwrap(),
            vec![ConnectionArgument::new("-y").unwrap()],
            vec![ConnectionEnvName::new("NOTES_KEY").unwrap()],
        )
        .unwrap()
    }

    #[test]
    fn a_connection_is_recorded_beside_the_rest_and_read_back() {
        let original = "# my notes\n[settings]\nlanguage = \"en\"\n";
        let (_temp, path) = write(original);
        let store = ConfigStore::new(&path);
        store.save_connection(&agenda("c1")).unwrap();

        let text = fs::read_to_string(&path).unwrap();
        assert!(text.starts_with(original), "{text}");
        assert!(text.contains("[connections.c1]"), "{text}");
        assert!(
            text.contains("url = \"https://mcp.example.com/agenda\""),
            "{text}"
        );
        assert_eq!(store.connections().unwrap(), [agenda("c1")]);

        store.remove_connection(&ConnectionId::new("c1")).unwrap();
        assert_eq!(store.connections().unwrap(), Vec::<Connection>::new());
    }

    #[test]
    fn a_local_connection_keeps_its_variable_names_only_in_the_file() {
        let (_temp, path) = write("");
        let store = ConfigStore::new(&path);
        store.save_connection(&notes("c2")).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("command = \"npx\""), "{text}");
        assert!(text.contains("args = [\"-y\"]"), "{text}");
        assert!(text.contains("env = [\"NOTES_KEY\"]"), "{text}");
        assert!(!text.contains("NOTES_KEY="), "{text}");
        assert!(!text.contains("secret"), "{text}");
        assert_eq!(store.connections().unwrap(), [notes("c2")]);
    }

    #[test]
    fn a_connection_with_an_unknown_key_or_a_bad_address_is_refused() {
        let (_temp, path) = write(
            "[connections.c1]\nname = \"Agenda\"\nurl = \"https://mcp.example.com\"\ntoken = \"x\"\n",
        );
        assert!(ConfigStore::new(&path).connections().is_err());
        let (_temp, path) =
            write("[connections.c1]\nname = \"Agenda\"\nurl = \"http://mcp.example.com\"\n");
        assert!(ConfigStore::new(&path).connections().is_err());
        let (_temp, path) = write(
            "[connections.c1]\nname = \"Notes\"\ncommand = \"npx\"\nargs = [\"x\"]\nvalue = \"secret\"\n",
        );
        assert!(ConfigStore::new(&path).connections().is_err());
        let (_temp, path) = write(
            "[connections.c1]\nname = \"Notes\"\ncommand = \"npx\"\nurl = \"https://mcp.example.com\"\n",
        );
        assert!(ConfigStore::new(&path).connections().is_err());
    }

    #[test]
    fn a_connection_recorded_before_the_service_description_still_reads() {
        let (_temp, path) = write(
            "[connections.calendar]\nname = \"Google Agenda\"\nurl = \"https://calendarmcp.googleapis.com/mcp/v1\"\npublisher = \"Google\"\n",
        );
        assert_eq!(
            ConfigStore::new(&path).connections().unwrap(),
            [Connection::Online {
                id: ConnectionId::new("calendar"),
                name: ConnectionText::new("Google Agenda").unwrap(),
                url: ConnectionUrl::parse("https://calendarmcp.googleapis.com/mcp/v1").unwrap(),
                publisher: Some(ConnectionText::new("Google").unwrap()),
            }]
        );
    }

    #[test]
    fn the_tokens_go_to_the_credential_store_never_to_the_file() {
        let (_temp, path) = write("");
        let store = ConfigStore::new(&path).with_secrets(Secrets::in_memory());
        let id = ConnectionId::new("c1");
        store.save_connection(&agenda("c1")).unwrap();
        ConnectionVault::save(
            &store,
            &id,
            &ConnectionSecret::OAuth,
            "{\"access\":\"secret-token\"}",
        )
        .unwrap();

        assert!(!fs::read_to_string(&path).unwrap().contains("secret-token"));
        assert_eq!(
            ConnectionVault::load(&store, &id, &ConnectionSecret::OAuth)
                .unwrap()
                .as_deref(),
            Some("{\"access\":\"secret-token\"}")
        );
        ConnectionVault::clear(&store, &id, &ConnectionSecret::OAuth).unwrap();
        assert_eq!(
            ConnectionVault::load(&store, &id, &ConnectionSecret::OAuth).unwrap(),
            None
        );
    }

    #[test]
    fn every_piece_of_a_long_sign_in_has_a_name_of_its_own() {
        let id = ConnectionId::new("c1");
        let part = |generation, index| {
            secret_name(&id, &ConnectionSecret::OAuthPart { generation, index })
        };
        assert_eq!(part(1, 2), "mcp:c1/oauth/1/2");
        let account = ConnectionId::new("plugin:jarvis.echo:echo");
        assert_eq!(
            secret_name(&account, &ConnectionSecret::OAuth),
            "plugin:jarvis.echo:echo/oauth"
        );
        let names = [
            secret_name(&id, &ConnectionSecret::OAuth),
            part(0, 0),
            part(0, 1),
            part(1, 0),
        ];
        let distinct: std::collections::HashSet<_> = names.iter().collect();
        assert_eq!(distinct.len(), names.len());
    }

    #[test]
    fn a_variable_value_is_kept_by_connection_and_name_never_in_the_file() {
        let (_temp, path) = write("");
        let store = ConfigStore::new(&path).with_secrets(Secrets::in_memory());
        let id = ConnectionId::new("c2");
        let key = ConnectionSecret::Environment(ConnectionEnvName::new("NOTES_KEY").unwrap());
        let other = ConnectionSecret::Environment(ConnectionEnvName::new("OTHER_KEY").unwrap());
        store.save_connection(&notes("c2")).unwrap();
        ConnectionVault::save(&store, &id, &key, "a-secret-value").unwrap();
        ConnectionVault::save(&store, &id, &other, "other").unwrap();
        assert!(
            !fs::read_to_string(&path)
                .unwrap()
                .contains("a-secret-value")
        );
        assert_eq!(
            ConnectionVault::load(&store, &id, &key).unwrap().as_deref(),
            Some("a-secret-value")
        );
        ConnectionVault::clear(&store, &id, &key).unwrap();
        assert_eq!(ConnectionVault::load(&store, &id, &key).unwrap(), None);
        assert_eq!(
            ConnectionVault::load(&store, &id, &other)
                .unwrap()
                .as_deref(),
            Some("other")
        );
    }

    #[test]
    fn without_a_credential_store_no_secret_is_kept() {
        let (_temp, path) = write("");
        let store = ConfigStore::new(&path);
        let id = ConnectionId::new("c1");
        assert!(ConnectionVault::save(&store, &id, &ConnectionSecret::OAuth, "x").is_err());
        assert!(ConnectionVault::load(&store, &id, &ConnectionSecret::OAuth).is_err());
        ConnectionVault::clear(&store, &id, &ConnectionSecret::OAuth).unwrap();
    }
}
