//! The core tool that links an account Jarvis knows (ADR-0134): « lis mes
//! mails » with no mailbox linked. `connections.link` takes an account of the
//! catalogue (Gmail, Google Agenda, Google Drive, Sheets, Docs, Slides), never
//! an address. The gate asks it on a card whatever the tool's permission
//! (`permissions/connections_card.rs`);
//! once allowed, the sign-in page opens in the browser, and the call ends
//! when the account is linked or cannot be. Its tools then join the turn, so
//! the model goes on with the request the user made.
//!
//! A leaf beside `connections_tool`, whose [`ConnectionLink`] reaches the
//! connection host: the agent loop and the permission gate name it.

use std::time::Duration;

use jarvis_protocol::{
    CORE_PLUGIN, CatalogueId, ChatMessage, ConnectionFailure, ConnectionState, CoreToolName,
    Decision, Lang, ToolCall, ToolSpec,
};
use serde::Deserialize;
use serde_json::json;
use tokio::time::Instant;
use tracing::Instrument;

use crate::connections_tool::{ConnectionLink, LinkableAccount, Linking};
use crate::mail_plugin;

/// Name of the core tool that links an account.
pub(crate) const CONNECTIONS_LINK: &str = CoreToolName::ConnectionsLink.as_str();

/// How long the turn waits for an account to be linked: the 10 min a sign-in
/// may take in the browser and the two connection attempts around it, 30 s
/// each (`docs/rules/numbers.md`). The connection ends before; this bounds
/// the turn if its task does not.
const LINK_WAIT: Duration = Duration::from_mins(11);

/// What the model reads when it asks to link an account that is not among
/// those the user can link.
const NOT_LINKABLE: &str = "Not run: this account is already linked, or cannot be linked here \
     (the user links one in Fonctions). Use its own tools if you have them; load them first with tools.load when they are not \
     offered.";

/// The arguments of `connections.link`, parsed strictly: the model's output
/// is untrusted (ADR-0007).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LinkArgs {
    account: CatalogueId,
}

/// The tool as the model sees it.
pub(crate) fn spec() -> ToolSpec {
    ToolSpec {
        name: CONNECTIONS_LINK.to_owned(),
        description: "Link an account: the user confirms.".to_owned(),
        // No `additionalProperties`: `check` refuses any other argument, and
        // the definition is sent with every request.
        input_schema: json!({
            "type": "object",
            "properties": {
                "account": {
                    "type": "string",
                    "enum": [
                        CatalogueId::Gmail,
                        CatalogueId::GoogleCalendar,
                        CatalogueId::GoogleDrive,
                        CatalogueId::GoogleSheets,
                        CatalogueId::GoogleDocs,
                        CatalogueId::GoogleSlides,
                    ],
                },
            },
            "required": ["account"],
        }),
    }
}

/// Whether `call` is the core's `connections.link`.
pub(crate) fn is_link(call: &ToolCall) -> bool {
    call.plugin_id.as_str() == CORE_PLUGIN && call.tool == CONNECTIONS_LINK
}

/// The account `call` names.
///
/// # Errors
///
/// A reason the model can read: no account, one Jarvis does not know, or an
/// unknown field.
pub(crate) fn account(call: &ToolCall) -> Result<CatalogueId, String> {
    LinkArgs::deserialize(&call.arguments)
        .map(|args| args.account)
        .map_err(|err| format!("connections.link takes one account it lists: {err}"))
}

/// What the user is told of `call`, a `connections.link`: the account linked
/// when it is `done`, else the step that was not. `None` for any other call,
/// and for an account Jarvis does not know.
pub(crate) fn receipt(call: &ToolCall, done: bool, lang: Lang) -> Option<String> {
    if !is_link(call) {
        return None;
    }
    let name = account_name(account(call).ok()?, lang);
    Some(match (done, lang) {
        (true, Lang::Fr) => format!("Compte lié : {name}"),
        (true, Lang::En) => format!("Account linked: {name}"),
        (false, Lang::Fr) => format!("Lier {name}"),
        (false, Lang::En) => format!("Link {name}"),
    })
}

/// The name of `account` for the user: in French, the one its entry of the
/// catalogue has, which a test of `connections/catalogue.rs` holds.
pub(crate) const fn account_name(account: CatalogueId, lang: Lang) -> &'static str {
    match (account, lang) {
        (CatalogueId::Gmail, _) => "Gmail",
        (CatalogueId::GoogleCalendar, Lang::Fr) => "Google Agenda",
        (CatalogueId::GoogleCalendar, Lang::En) => "Google Calendar",
        (CatalogueId::GoogleDrive, _) => "Google Drive",
        (CatalogueId::GoogleSheets, _) => "Google Sheets",
        (CatalogueId::GoogleDocs, _) => "Google Docs",
        (CatalogueId::GoogleSlides, _) => "Google Slides",
    }
}

/// Whether the arguments of `call` can be read.
///
/// # Errors
///
/// A reason the model can read, as [`account`] gives it.
pub(crate) fn check(call: &ToolCall) -> Result<(), String> {
    if !is_link(call) {
        return Ok(());
    }
    account(call).map(drop)
}

/// The calls of one answer, each with the model's id for it.
type Calls = Vec<(String, ToolCall)>;

/// Splits `calls` into those that may run and the answers to each
/// `connections.link` of an account not among the `linkable` ones, or of the
/// Gmail the mail plugin stands in for when `mail_served`: no card offers to
/// link either. Arguments that cannot be read are the gate's to refuse.
pub(crate) fn split_linked(
    calls: Calls,
    linkable: &[LinkableAccount],
    mail_served: bool,
) -> (Calls, Vec<ChatMessage>) {
    let mut run = Calls::with_capacity(calls.len());
    let mut linked = Vec::new();
    for (call_id, call) in calls {
        let named = is_link(&call).then(|| account(&call).ok()).flatten();
        let refusal = named.and_then(|id| match linkable.iter().find(|known| known.id == id) {
            None => Some(NOT_LINKABLE),
            Some(known) if mail_served && mail_plugin::stands_in(known) => {
                Some(mail_plugin::GMAIL_GIVES_WAY)
            }
            Some(_) => None,
        });
        if let Some(refusal) = refusal {
            linked.push(ChatMessage::Tool {
                call_id,
                text: refusal.to_owned(),
            });
        } else {
            run.push((call_id, call));
        }
    }
    (run, linked)
}

/// An account being linked, from its card's « oui » until it is linked or
/// cannot be.
pub(crate) struct Started {
    account: CatalogueId,
    linking: Linking,
    /// When the turn stops waiting ([`LINK_WAIT`]).
    until: Instant,
}

/// Starts an allowed `connections.link` through `link`. It runs only when the
/// gate asked it on a card and the user allowed it. The connection starts in a
/// task of its own: a turn cancelled meanwhile never leaves it half recorded,
/// and a sign-in under way goes on without the turn.
///
/// # Errors
///
/// A reason the model can read: arguments that cannot be read, a call the
/// user did not confirm, or nothing answers the tool.
pub(crate) async fn start(link: &ConnectionLink, call: &ToolCall) -> Result<Started, String> {
    let account = account(call)?;
    if call.decision != Some(Decision::Ask) {
        return Err("an account is linked only once the user confirms it on its card".to_owned());
    }
    let control = link.control().ok_or("the connections cannot be reached")?;
    let until = Instant::now() + LINK_WAIT;
    let linking = tokio::spawn(control.link(account).in_current_span())
        .await
        .map_err(|err| {
            tracing::error!(error = %err, "linking an account stopped");
            "the account could not be linked".to_owned()
        })??;
    Ok(Started {
        account,
        linking,
        until,
    })
}

/// Whether the attempt is over. `Disconnected` is never the start here: the
/// host left it before giving the state to follow.
const fn is_over(state: &ConnectionState) -> bool {
    matches!(
        state,
        ConnectionState::Connected { .. }
            | ConnectionState::Failed { .. }
            | ConnectionState::Disconnected
    )
}

impl Started {
    /// Waits until the sign-in page is open, and says so, or until the
    /// attempt ended without one.
    pub(crate) async fn signs_in(&mut self) -> bool {
        let page = self
            .linking
            .state
            .wait_for(|state| *state == ConnectionState::Authorizing || is_over(state));
        let open = tokio::time::timeout_at(self.until, page).await;
        matches!(open, Ok(Ok(state)) if *state == ConnectionState::Authorizing)
    }

    /// What Jarvis shows while the page is open, in `lang`. It is never said
    /// aloud: his own « stop », heard by the microphone, would end the turn.
    pub(crate) fn awaited(&self, lang: Lang) -> String {
        let name = &self.linking.name;
        match lang {
            Lang::Fr => format!(
                "J'attends que tu te connectes à {name} dans ton navigateur. Pour ne plus \
                 attendre, dis « Jarvis, stop »."
            ),
            Lang::En => format!(
                "Waiting for you to sign in to {name} in your browser. To stop waiting, say \
                 « Jarvis, stop »."
            ),
        }
    }

    /// Waits until the account is linked or cannot be, and says which.
    ///
    /// # Errors
    ///
    /// A reason the model can read: a sign-in refused or left, or a server
    /// that does not answer.
    pub(crate) async fn ended(self) -> Result<String, String> {
        let Self {
            account,
            linking: Linking { name, mut state },
            until,
        } = self;
        let Ok(ended) = tokio::time::timeout_at(until, state.wait_for(is_over)).await else {
            tracing::warn!("the sign-in did not end in time");
            return Err(format!("{name} is not linked yet: its sign-in did not end"));
        };
        let failure = match ended.as_deref() {
            Ok(ConnectionState::Connected { .. }) => return Ok(linked(account, name.as_str())),
            Ok(ConnectionState::Failed { failure }) => Some(*failure),
            // Disconnected or removed by the user meanwhile.
            Ok(_) | Err(_) => None,
        };
        Err(format!("{name} is not linked: {}", why(failure)))
    }
}

/// What the model reads once `account`, known as `name`, is linked.
fn linked(account: CatalogueId, name: &str) -> String {
    let drafts = match account {
        CatalogueId::Gmail => {
            " A mail you write as a draft is not sent: say it is in the user's drafts."
        }
        CatalogueId::GoogleCalendar
        | CatalogueId::GoogleDrive
        | CatalogueId::GoogleSheets
        | CatalogueId::GoogleDocs
        | CatalogueId::GoogleSlides => "",
    };
    format!(
        "{name} is linked and its tools are available. Go on with the user's request now, with \
         them; when they are not offered yet, load them first with tools.load.{drafts}"
    )
}

/// Why an account is not linked, for the model to tell the user.
const fn why(failure: Option<ConnectionFailure>) -> &'static str {
    match failure {
        None => "the user stopped it in Fonctions",
        Some(ConnectionFailure::AuthorizationRefused) => {
            "the sign-in was refused or not finished in the browser"
        }
        Some(ConnectionFailure::AuthorizationTimedOut) => {
            "the sign-in page was left without an answer"
        }
        Some(ConnectionFailure::BrowserUnavailable) => "the browser could not be opened",
        Some(ConnectionFailure::VaultUnavailable) => {
            "the system's credential store could not keep the sign-in"
        }
        Some(
            ConnectionFailure::Unreachable | ConnectionFailure::TimedOut | ConnectionFailure::Lost,
        ) => "its server did not answer; the user can check the network and ask again",
        Some(
            ConnectionFailure::NotMcp
            | ConnectionFailure::AuthorizationUnsupported
            | ConnectionFailure::ClientMissing
            | ConnectionFailure::ToolTaken,
        ) => "Jarvis could not connect to it",
    }
}

#[cfg(test)]
mod tests;
