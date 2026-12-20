//! The connections the user added (ADR-0102): their name, address and
//! publisher under `[connections."<id>"]` of `config.toml`, their tokens
//! in the system credential store under `mcp:<id>/oauth`, never in the file.

use jarvis_protocol::{Connection, ConnectionId, ConnectionStore, ConnectionVault, StoreError};
use toml_edit::{Item, Table};

use super::ConfigStore;
use crate::config::Config;
use crate::config::edit::table_in;
use crate::secrets::Secrets;

/// The table of `config.toml` that holds the connections.
const TABLE: &str = "connections";

/// The name of a connection's tokens in the credential store: under the
/// owner of its tools, which no plugin id can be.
fn secret_name(id: &ConnectionId) -> String {
    format!("{}/oauth", id.owner().as_str())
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
        Ok(file
            .connections
            .into_iter()
            .map(|(id, saved)| saved.into_connection(id))
            .collect())
    }

    fn save_connection(&self, connection: &Connection) -> Result<(), StoreError> {
        self.record(|document, _| {
            let Some(connections) =
                table_in(document.as_item_mut(), TABLE).and_then(Item::as_table_like_mut)
            else {
                return;
            };
            let mut table = Table::new();
            table.insert("name", toml_edit::value(connection.name.as_str()));
            table.insert("url", toml_edit::value(connection.url.as_str()));
            if let Some(publisher) = &connection.publisher {
                table.insert("publisher", toml_edit::value(publisher.as_str()));
            }
            connections.insert(connection.id.as_str(), Item::Table(table));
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
    fn load(&self, id: &ConnectionId) -> Result<Option<String>, StoreError> {
        store(self, StoreError::Read)?
            .get(&secret_name(id))
            .map_err(|err| StoreError::Read(err.to_string()))
    }

    fn save(&self, id: &ConnectionId, value: &str) -> Result<(), StoreError> {
        store(self, StoreError::Write)?
            .set(&secret_name(id), value)
            .map_err(|err| StoreError::Write(err.to_string()))
    }

    fn clear(&self, id: &ConnectionId) -> Result<(), StoreError> {
        // No credential store holds no tokens: nothing to clear.
        let Some(secrets) = self.secrets.as_ref() else {
            return Ok(());
        };
        secrets
            .delete(&secret_name(id))
            .map(|_existed| ())
            .map_err(|err| StoreError::Write(err.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use jarvis_protocol::{ConnectionText, ConnectionUrl};

    use super::*;
    use crate::config_store::test_files::write;

    fn agenda(id: &str) -> Connection {
        Connection {
            id: ConnectionId::new(id),
            name: ConnectionText::new("Agenda").unwrap(),
            url: ConnectionUrl::parse("https://mcp.example.com/agenda").unwrap(),
            publisher: Some(ConnectionText::new("Example").unwrap()),
        }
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
        assert_eq!(store.connections().unwrap(), [agenda("c1")]);

        store.remove_connection(&ConnectionId::new("c1")).unwrap();
        assert_eq!(store.connections().unwrap(), Vec::<Connection>::new());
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
    }

    #[test]
    fn the_tokens_go_to_the_credential_store_never_to_the_file() {
        let (_temp, path) = write("");
        let store = ConfigStore::new(&path).with_secrets(Secrets::in_memory());
        let id = ConnectionId::new("c1");
        store.save_connection(&agenda("c1")).unwrap();
        ConnectionVault::save(&store, &id, "{\"access\":\"secret-token\"}").unwrap();

        assert!(!fs::read_to_string(&path).unwrap().contains("secret-token"));
        assert_eq!(
            ConnectionVault::load(&store, &id).unwrap().as_deref(),
            Some("{\"access\":\"secret-token\"}")
        );
        ConnectionVault::clear(&store, &id).unwrap();
        assert_eq!(ConnectionVault::load(&store, &id).unwrap(), None);
    }

    #[test]
    fn without_a_credential_store_no_token_is_kept() {
        let (_temp, path) = write("");
        let store = ConfigStore::new(&path);
        let id = ConnectionId::new("c1");
        assert!(ConnectionVault::save(&store, &id, "x").is_err());
        assert!(ConnectionVault::load(&store, &id).is_err());
        ConnectionVault::clear(&store, &id).unwrap();
    }
}
