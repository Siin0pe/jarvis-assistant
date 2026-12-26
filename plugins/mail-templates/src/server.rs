//! The MCP side: the tools, their arguments from the model, and the
//! plugin's record of templates.

use std::collections::BTreeMap;
use std::future::Future;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use rmcp::ServerHandler;
use rmcp::handler::server::tool::parse_json_object;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ErrorData,
    ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig,
};
use rmcp::service::{RequestContext, RoleServer};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use tokio::sync::Mutex;

use crate::book::Book;
use crate::error::TemplatesError;
use crate::names::TemplatesTool;
use crate::template::{Filled, Template};

mod tools;

struct Inner {
    folder: PathBuf,
    book: Arc<Mutex<Book>>,
}

/// The mail templates plugin's MCP server.
#[derive(Clone)]
pub struct TemplatesServer {
    inner: Arc<Inner>,
}

impl std::fmt::Debug for TemplatesServer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TemplatesServer").finish_non_exhaustive()
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct NoArgs {}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AddArgs {
    name: String,
    #[serde(default)]
    subject: String,
    body: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct UpdateArgs {
    name: String,
    #[serde(default)]
    new_name: Option<String>,
    #[serde(default)]
    subject: String,
    body: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct NameArgs {
    name: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FillArgs {
    name: String,
    #[serde(default)]
    fields: BTreeMap<String, String>,
}

impl TemplatesServer {
    /// The server over the record of `folder`.
    ///
    /// # Errors
    ///
    /// [`TemplatesError`] when the plugin's file cannot be read.
    pub fn open(folder: impl Into<PathBuf>) -> Result<Self, TemplatesError> {
        let folder = folder.into();
        let book = Book::load(&folder)?;
        Ok(Self {
            inner: Arc::new(Inner {
                folder,
                book: Arc::new(Mutex::new(book)),
            }),
        })
    }

    async fn list(&self, _: NoArgs) -> Result<String, TemplatesError> {
        let book = self.inner.book.lock().await;
        if book.templates.is_empty() {
            return Ok("The user has no mail template.".to_owned());
        }
        let mut text = String::from("Mail templates:");
        for template in &book.templates {
            let fields = template.fields();
            let fields = if fields.is_empty() {
                "no field".to_owned()
            } else {
                format!("fields: {}", fields.join(", "))
            };
            text.extend([
                "\n- « ",
                template.name.as_str(),
                " » · ",
                fields.as_str(),
                "\n  Subject: ",
                template.subject.as_str(),
                "\n  Text: ",
                template.body.replace('\n', "\n  ").as_str(),
            ]);
        }
        Ok(text)
    }

    async fn add(&self, arguments: AddArgs) -> Result<String, TemplatesError> {
        let template = Template::new(&arguments.name, &arguments.subject, arguments.body)?;
        self.change(move |book| {
            let added = book.add(template)?;
            let fields = added.fields();
            Ok(if fields.is_empty() {
                format!("Template « {} » kept, with no field.", added.name)
            } else {
                format!(
                    "Template « {} » kept, with the fields {}.",
                    added.name,
                    fields.join(", ")
                )
            })
        })
        .await
    }

    async fn update(&self, arguments: UpdateArgs) -> Result<String, TemplatesError> {
        let name = arguments.new_name.as_deref().unwrap_or(&arguments.name);
        let template = Template::new(name, &arguments.subject, arguments.body)?;
        self.change(move |book| {
            let changed = book.replace(&arguments.name, template)?;
            Ok(format!("Template « {} » changed.", changed.name))
        })
        .await
    }

    async fn remove(&self, arguments: NameArgs) -> Result<String, TemplatesError> {
        self.change(move |book| {
            let removed = book.remove(&arguments.name)?;
            Ok(format!("Template « {} » removed.", removed.name))
        })
        .await
    }

    async fn fill(&self, arguments: FillArgs) -> Result<String, TemplatesError> {
        let book = self.inner.book.lock().await;
        let template = book.template(&arguments.name)?;
        Ok(match template.fill(&arguments.fields)? {
            Filled::Missing(fields) => format!(
                "The template « {} » still needs a value for: {}. Ask the user for them in one \
                 short question, then call mail_templates.fill again with every field.",
                template.name,
                fields.join(", ")
            ),
            Filled::Mail { subject, body } => format!(
                "Template « {} » filled; nothing is sent.\nSubject: {subject}\nText:\n{body}\n\n\
                 To send it, call the send tool of the user's mail (mail.send, or a Gmail or \
                 Outlook connection's) with exactly this subject and this text, to the recipient the user named; the \
                 user approves the mail on its card. When no tool that sends mail is offered, \
                 say that the user must first turn on the Mail plugin or connect Gmail or Outlook.",
                template.name
            ),
        })
    }

    /// Applies `change` to the record and saves it; the record in memory
    /// changes only once it is saved. The save runs in a task of its own
    /// that holds the record's lock, so a call cancelled meanwhile never
    /// lets two saves land out of order.
    async fn change<T: Send + 'static>(
        &self,
        change: impl FnOnce(&mut Book) -> Result<T, TemplatesError> + Send + 'static,
    ) -> Result<T, TemplatesError> {
        let mut guard = Arc::clone(&self.inner.book).lock_owned().await;
        let folder = self.inner.folder.clone();
        let task = tokio::spawn(async move {
            let mut next = guard.clone();
            let value = change(&mut next)?;
            let at = folder.clone();
            let saved = tokio::task::spawn_blocking(move || next.save(&folder).map(|()| next))
                .await
                .map_err(|error| TemplatesError::Io {
                    path: at,
                    source: io::Error::other(error),
                })??;
            *guard = saved;
            Ok(value)
        });
        task.await.map_err(|error| TemplatesError::Io {
            path: self.inner.folder.clone(),
            source: io::Error::other(error),
        })?
    }
}

impl ServerHandler for TemplatesServer {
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
        let Some(tool) = TemplatesTool::from_name(request.name.as_ref()) else {
            return Err(ErrorData::invalid_params(
                format!("unknown tool {}", request.name.as_ref()),
                None,
            ));
        };
        let done = match tool {
            TemplatesTool::List => self.list(parse(arguments)?).await,
            TemplatesTool::Add => self.add(parse(arguments)?).await,
            TemplatesTool::Update => self.update(parse(arguments)?).await,
            TemplatesTool::Remove => self.remove(parse(arguments)?).await,
            TemplatesTool::Fill => self.fill(parse(arguments)?).await,
        };
        Ok(match done {
            Ok(text) => CallToolResult::success(vec![ContentBlock::text(text)]),
            Err(error) => CallToolResult::error(vec![ContentBlock::text(error.to_string())]),
        }
        .into())
    }
}

fn parse<T: DeserializeOwned>(arguments: Map<String, Value>) -> Result<T, ErrorData> {
    parse_json_object(arguments)
}
