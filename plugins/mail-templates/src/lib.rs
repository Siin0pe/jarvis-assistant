//! `jarvis.mail_templates`: the mail templates plugin's MCP server. It keeps
//! the user's mail templates, each a name, a subject and a text with fields
//! written in braces (`{prénom}`), and fills one with the values the model
//! gives, naming the fields still without a value so the model asks the user
//! for them.
//!
//! It sends nothing: the filled mail goes out through the send tool of the
//! user's mail connection (Gmail, Outlook), asked on that tool's card
//! (ADR-0098). Its record is `mail-templates.json` under
//! `<data folder>/plugin-data/jarvis.mail_templates/`.
//!
//! ```
//! assert_eq!(jarvis_mail_templates::MAX_TEMPLATES, 20);
//! ```

#![forbid(unsafe_code)]
mod book;
mod error;
mod names;
mod server;
mod template;

pub use error::TemplatesError;
pub use server::TemplatesServer;
pub use template::MAX_TEMPLATES;
