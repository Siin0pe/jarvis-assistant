//! The MCP side: the tools, their arguments from the model, and the plugin's
//! record of notes.

use std::collections::BTreeMap;
use std::future::Future;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use jarvis_protocol::MCP_META_NAMES;
use jiff::ZonedDateTime;
use rmcp::ServerHandler;
use rmcp::handler::server::tool::parse_json_object;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ErrorData,
    ListToolsResult, MetaObject, PaginatedRequestParams, ServerCapabilities, ServerConfig,
};
use rmcp::service::{RequestContext, RoleServer};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use tokio::sync::Mutex;

use crate::book::Book;
use crate::error::NotesError;
use crate::names::NotesTool;

mod tools;

/// The most notes one listing gives, proposed (ADR-0237).
const MAX_LISTED: usize = 50;

struct Inner {
    folder: PathBuf,
    book: Arc<Mutex<Book>>,
}

/// The notes plugin's MCP server.
#[derive(Clone)]
pub struct NotesServer {
    inner: Arc<Inner>,
}

impl std::fmt::Debug for NotesServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NotesServer").finish_non_exhaustive()
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AddArgs {
    text: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ListArgs {
    #[serde(default)]
    query: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateArgs {
    id: String,
    text: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct IdArgs {
    id: String,
}

impl NotesServer {
    /// The server over the record of `folder`.
    ///
    /// # Errors
    ///
    /// [`NotesError`] when the plugin's file cannot be read.
    pub fn open(folder: impl Into<PathBuf>) -> Result<Self, NotesError> {
        let folder = folder.into();
        let book = Book::load(&folder)?;
        Ok(Self {
            inner: Arc::new(Inner {
                folder,
                book: Arc::new(Mutex::new(book)),
            }),
        })
    }

    async fn add(
        &self,
        arguments: AddArgs,
    ) -> Result<(String, BTreeMap<String, String>), NotesError> {
        let today = ZonedDateTime::now().date();
        self.change(move |book| {
            let added = book.add(arguments.text, today)?;
            Ok((
                format!("Note kept, with the id {}:\n{}", added.id(), added.line()),
                BTreeMap::from([(added.id(), added.name())]),
            ))
        })
        .await
    }

    async fn list(
        &self,
        arguments: ListArgs,
    ) -> Result<(String, BTreeMap<String, String>), NotesError> {
        let book = self.inner.book.lock().await;
        if book.is_empty() {
            return Ok(("The user has no note.".to_owned(), BTreeMap::new()));
        }
        let found = book.search(arguments.query.as_deref().unwrap_or_default());
        if found.is_empty() {
            return Ok((
                "No note holds the text of the query.".to_owned(),
                BTreeMap::new(),
            ));
        }
        let (count, total) = (found.len(), book.len());
        let plural = if total == 1 { "" } else { "s" };
        // A search's count is said apart from the total of the notes.
        let counted = if count < total {
            format!("{count} of {total} note{plural} match the query")
        } else {
            format!("{total} note{plural}")
        };
        let mut text = if count > MAX_LISTED {
            format!("{counted}; only the {MAX_LISTED} newest are listed:")
        } else {
            format!("{counted}, the newest first:")
        };
        let names = found
            .iter()
            .take(MAX_LISTED)
            .map(|note| (note.id(), note.name()))
            .collect();
        for note in found.into_iter().take(MAX_LISTED) {
            text.extend(["\n", note.line().as_str()]);
        }
        Ok((text, names))
    }

    async fn read(&self, arguments: IdArgs) -> Result<String, NotesError> {
        let book = self.inner.book.lock().await;
        Ok(book.note(&arguments.id)?.full())
    }

    async fn update(
        &self,
        arguments: UpdateArgs,
    ) -> Result<(String, BTreeMap<String, String>), NotesError> {
        self.change(move |book| {
            let changed = book.replace(&arguments.id, arguments.text)?;
            // The new line: a removal's card never shows the old name alone.
            Ok((
                format!("Note {} changed:\n{}", changed.id(), changed.line()),
                BTreeMap::from([(changed.id(), changed.name())]),
            ))
        })
        .await
    }

    async fn remove(&self, arguments: IdArgs) -> Result<String, NotesError> {
        self.change(move |book| {
            let removed = book.remove(&arguments.id)?;
            Ok(format!("Note {} removed.", removed.id()))
        })
        .await
    }

    /// Applies `change` to the record and saves it; the record in memory
    /// changes only once it is saved. The save runs in a task of its own
    /// that holds the record's lock, so a call cancelled meanwhile never
    /// lets two saves land out of order.
    async fn change<T: Send + 'static>(
        &self,
        change: impl FnOnce(&mut Book) -> Result<T, NotesError> + Send + 'static,
    ) -> Result<T, NotesError> {
        let mut guard = Arc::clone(&self.inner.book).lock_owned().await;
        let folder = self.inner.folder.clone();
        let task = tokio::spawn(async move {
            let mut next = guard.clone();
            let value = change(&mut next)?;
            let at = folder.clone();
            let saved = tokio::task::spawn_blocking(move || next.save(&folder).map(|()| next))
                .await
                .map_err(|error| NotesError::Io {
                    path: at,
                    source: io::Error::other(error),
                })??;
            *guard = saved;
            Ok(value)
        });
        task.await.map_err(|error| NotesError::Io {
            path: self.inner.folder.clone(),
            source: io::Error::other(error),
        })?
    }
}

impl ServerHandler for NotesServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
    }

    fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> impl Future<Output = Result<ListToolsResult, ErrorData>> + Send + '_ {
        std::future::ready(Ok(ListToolsResult::with_all_items(tools::list())))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let arguments = request.arguments.unwrap_or_default();
        let Some(tool) = NotesTool::from_name(request.name.as_ref()) else {
            return Err(ErrorData::invalid_params(
                format!("unknown tool {}", request.name.as_ref()),
                None,
            ));
        };
        let done = match tool {
            NotesTool::Add => self.add(parse(arguments)?).await,
            NotesTool::List => self.list(parse(arguments)?).await,
            NotesTool::Read => self
                .read(parse(arguments)?)
                .await
                .map(|text| (text, BTreeMap::new())),
            NotesTool::Update => self.update(parse(arguments)?).await,
            NotesTool::Remove => self
                .remove(parse(arguments)?)
                .await
                .map(|text| (text, BTreeMap::new())),
        };
        Ok(match done {
            Ok((text, names)) => answered(text, names),
            Err(error) => CallToolResult::error(vec![ContentBlock::text(error.to_string())]).into(),
        })
    }
}

/// A successful result, with the names of the notes it lists in `_meta`
/// (ADR-0239).
fn answered(text: String, names: BTreeMap<String, String>) -> CallToolResponse {
    let mut result = CallToolResult::success(vec![ContentBlock::text(text)]);
    if !names.is_empty() {
        let names = names
            .into_iter()
            .map(|(id, name)| (id, Value::String(name)))
            .collect();
        let mut meta = Map::with_capacity(1);
        meta.insert(MCP_META_NAMES.to_owned(), Value::Object(names));
        result.meta = Some(MetaObject(meta));
    }
    result.into()
}

fn parse<T: DeserializeOwned>(arguments: Map<String, Value>) -> Result<T, ErrorData> {
    parse_json_object(arguments)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{
        AddArgs, CallToolResponse, IdArgs, ListArgs, MAX_LISTED, MCP_META_NAMES, NotesError,
        NotesServer, UpdateArgs, answered,
    };

    fn add(text: &str) -> AddArgs {
        AddArgs {
            text: text.to_owned(),
        }
    }

    async fn listed(server: &NotesServer) -> String {
        server.list(ListArgs { query: None }).await.unwrap().0
    }

    #[tokio::test]
    async fn adding_changing_and_listing_name_the_note_for_the_card() {
        let data = tempfile::tempdir().unwrap();
        let server = NotesServer::open(data.path()).unwrap();
        let (_, names) = server.add(add("le code du local")).await.unwrap();
        assert_eq!(
            names.get("n1").map(String::as_str),
            Some("le code du local")
        );
        let changed = UpdateArgs {
            id: "n1".to_owned(),
            text: "le garage".to_owned(),
        };
        let (_, names) = server.update(changed).await.unwrap();
        assert_eq!(names.get("n1").map(String::as_str), Some("le garage"));
        let (_, names) = server.list(ListArgs { query: None }).await.unwrap();
        assert_eq!(names.get("n1").map(String::as_str), Some("le garage"));
        let CallToolResponse::Complete(result) = answered("ok".to_owned(), names) else {
            panic!("a completed result");
        };
        let meta = result.meta.expect("names in _meta");
        assert_eq!(meta.0[MCP_META_NAMES]["n1"], "le garage");
    }

    #[tokio::test]
    async fn a_save_that_fails_leaves_the_notes_as_they_were() {
        let data = tempfile::tempdir().unwrap();
        let folder = data.path().join("notes");
        let server = NotesServer::open(&folder).unwrap();
        server.add(add("avant")).await.unwrap();
        let before = listed(&server).await;
        // A file where the folder was: nothing can be written there.
        let aside = data.path().join("aside");
        fs::rename(&folder, &aside).unwrap();
        fs::write(&folder, "").unwrap();
        let refused = server.add(add("après")).await;
        assert!(matches!(refused, Err(NotesError::Io { .. })), "{refused:?}");
        let id = "n1".to_owned();
        assert!(server.remove(IdArgs { id }).await.is_err());
        assert_eq!(listed(&server).await, before);
        fs::remove_file(&folder).unwrap();
        fs::rename(&aside, &folder).unwrap();
        let reopened = NotesServer::open(&folder).unwrap();
        assert_eq!(listed(&reopened).await, before);
    }

    #[tokio::test]
    async fn two_notes_added_at_once_are_both_kept() {
        let data = tempfile::tempdir().unwrap();
        let server = NotesServer::open(data.path()).unwrap();
        let (first, second) = tokio::join!(server.add(add("un")), server.add(add("deux")));
        first.unwrap();
        second.unwrap();
        let reopened = NotesServer::open(data.path()).unwrap();
        let text = listed(&reopened).await;
        assert!(text.contains("n1: « ") && text.contains("n2: « "), "{text}");
        assert!(
            text.contains("« un »") && text.contains("« deux »"),
            "{text}"
        );
    }

    #[tokio::test]
    async fn a_search_s_count_is_not_said_as_the_total() {
        let data = tempfile::tempdir().unwrap();
        let server = NotesServer::open(data.path()).unwrap();
        // The window reads this sentence to say there is no note.
        assert_eq!(listed(&server).await, "The user has no note.");
        server.add(add("le local")).await.unwrap();
        let text = listed(&server).await;
        assert!(text.starts_with("1 note, the newest first:"), "{text}");
        server.add(add("le garage")).await.unwrap();
        let query = Some("local".to_owned());
        let text = server.list(ListArgs { query }).await.unwrap().0;
        assert!(text.starts_with("1 of 2 notes match the query,"), "{text}");
    }

    #[tokio::test]
    async fn a_listing_is_cut_at_50_notes_and_says_the_total() {
        let data = tempfile::tempdir().unwrap();
        let server = NotesServer::open(data.path()).unwrap();
        for n in 1..=MAX_LISTED + 2 {
            server.add(add(&format!("note {n}"))).await.unwrap();
        }
        let text = listed(&server).await;
        assert!(
            text.starts_with("52 notes; only the 50 newest are listed:"),
            "{text}"
        );
        assert_eq!(text.lines().count(), MAX_LISTED + 1);
        assert!(text.contains("\n- n52: « note 52 »"), "{text}");
        assert!(!text.contains("- n2: "), "{text}");
        // A search that finds them all is cut the same way.
        let query = Some("NOTE".to_owned());
        let found = server.list(ListArgs { query }).await.unwrap().0;
        assert_eq!(found, text);
        let query = Some("2 note".to_owned());
        let found = server.list(ListArgs { query }).await.unwrap().0;
        assert_eq!(found, "No note holds the text of the query.");
    }
}
