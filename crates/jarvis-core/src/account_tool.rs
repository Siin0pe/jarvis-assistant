//! The core tool that links an account Jarvis knows (ADR-0134): « lis mes
//! mails » with no mailbox linked. `connections.link` takes an account of the
//! catalogue (Gmail, Google Agenda, Google Drive, Sheets, Docs, Slides,
//! Outlook, Agenda Outlook), never
//! an address. The gate asks it on a card whatever the tool's permission
//! (`permissions/connections_card.rs`);
//! once allowed, the sign-in page opens in the browser, and the call ends
//! when the account is linked or cannot be. Its tools then join the turn, so
//! the model goes on with the request the user made.
//!
//! A leaf beside `connections_tool`, whose [`ConnectionLink`] reaches the
//! connection host: the agent loop and the permission gate name it.

use jarvis_protocol::{
    CORE_PLUGIN, CatalogueId, ChatMessage, ConnectionState, CoreToolName, Decision, KnownServices,
    Lang, Localized, ToolCall, ToolSpec,
};
use serde::Deserialize;
use serde_json::json;
use tokio::time::Instant;
use tracing::Instrument;

use crate::connections_tool::{ConnectionLink, LINK_WAIT, LinkableAccount, Linking, why};
use crate::mail_plugin;
use crate::messages;

/// Name of the core tool that links an account.
pub(crate) const CONNECTIONS_LINK: &str = CoreToolName::ConnectionsLink.as_str();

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

/// The tool as the model sees it, offering `accounts`.
pub(crate) fn spec(accounts: &[CatalogueId]) -> ToolSpec {
    let listed: Vec<&str> = accounts.iter().map(CatalogueId::as_str).collect();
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
                    "enum": listed,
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
pub(crate) fn receipt(
    call: &ToolCall,
    done: bool,
    lang: Lang,
    known: &KnownServices,
) -> Option<String> {
    if !is_link(call) {
        return None;
    }
    let account = account(call).ok()?;
    let name = account_name(&account, lang, known)?;
    Some(if done {
        messages::account_linked(lang, &name)
    } else {
        messages::account_link(lang, &name)
    })
}

/// The name of `account` for the user, from its service's description;
/// `None` for an account Jarvis does not know.
pub(crate) fn account_name(
    account: &CatalogueId,
    lang: Lang,
    known: &KnownServices,
) -> Option<String> {
    known
        .service(account)
        .map(|server| server.entry.name.get(lang).to_owned())
}

/// Whether the arguments of `call` can be read and name a catalogue account.
///
/// # Errors
///
/// A reason the model can read, as [`account`] gives it, or that the account
/// is not one Jarvis knows.
pub(crate) fn check(call: &ToolCall, known: &KnownServices) -> Result<(), String> {
    if !is_link(call) {
        return Ok(());
    }
    let account = account(call)?;
    if known.service(&account).is_none() {
        return Err(format!(
            "connections.link takes one account it lists: {}",
            account.as_str()
        ));
    }
    Ok(())
}

/// The calls of one answer, each with the model's id for it.
type Calls = Vec<(String, ToolCall)>;

/// Splits `calls` into those that may run and the answers to each
/// `connections.link` of an account not among the `linkable` ones, or of the
/// mailbox a mail plugin stands in for when `mail_served`: no card offers to
/// link either. An account that is not linkable, an unknown id among them, is
/// answered with the ids that are. Arguments that cannot be read are the
/// gate's to refuse.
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
            None => Some(not_linkable(linkable, mail_served)),
            Some(known) if mail_served && mail_plugin::stands_in(known) => {
                Some(mail_plugin::MAILBOX_GIVES_WAY.to_owned())
            }
            Some(_) => None,
        });
        if let Some(text) = refusal {
            linked.push(ChatMessage::Tool { call_id, text });
        } else {
            run.push((call_id, call));
        }
    }
    (run, linked)
}

/// [`NOT_LINKABLE`], with the ids of the accounts that can be linked.
fn not_linkable(linkable: &[LinkableAccount], mail_served: bool) -> String {
    let ids: Vec<&str> = linkable
        .iter()
        .filter(|account| !(mail_served && mail_plugin::stands_in(account)))
        .map(|account| account.id.as_str())
        .collect();
    if ids.is_empty() {
        NOT_LINKABLE.to_owned()
    } else {
        format!(
            "{NOT_LINKABLE} Accounts that can be linked: {}.",
            ids.join(", ")
        )
    }
}

/// An account being linked, from its card's « oui » until it is linked or
/// cannot be.
pub(crate) struct Started {
    linking: Linking,
    /// What the model reads beyond « it is linked », from the service.
    note: String,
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
    let note = control.linked_note(&account);
    let until = Instant::now() + LINK_WAIT;
    let linking = tokio::spawn(control.link(account).in_current_span())
        .await
        .map_err(|err| {
            tracing::error!(error = %err, "linking an account stopped");
            "the account could not be linked".to_owned()
        })??;
    Ok(Started {
        linking,
        note,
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
        messages::account_awaited(lang, name.as_str())
    }

    /// Waits until the account is linked or cannot be, and says which.
    ///
    /// # Errors
    ///
    /// A reason the model can read: a sign-in refused or left, or a server
    /// that does not answer.
    pub(crate) async fn ended(self) -> Result<String, String> {
        let Self {
            linking: Linking { name, mut state },
            note,
            until,
        } = self;
        let Ok(ended) = tokio::time::timeout_at(until, state.wait_for(is_over)).await else {
            tracing::warn!("the sign-in did not end in time");
            return Err(format!("{name} is not linked yet: its sign-in did not end"));
        };
        let failure = match ended.as_deref() {
            Ok(ConnectionState::Connected { .. }) => {
                return Ok(linked(name.as_str(), &note));
            }
            Ok(ConnectionState::Failed { failure }) => Some(*failure),
            // Disconnected or removed by the user meanwhile.
            Ok(_) | Err(_) => None,
        };
        Err(format!("{name} is not linked: {}", why(failure)))
    }
}

/// What the model reads once `account`, known as `name`, is linked.
fn linked(name: &str, note: &str) -> String {
    format!(
        "{name} is linked and its tools are available. Go on with the user's request now, with \
         them; when they are not offered yet, load them first with tools.load.{note}"
    )
}

/// The label of the card's account-link button when `plan` asks to link one
/// account alone (ADR-0134), from its service's description.
pub(crate) fn link_label(
    plan: &jarvis_protocol::ToolPlan,
    known: &KnownServices,
) -> Option<Localized> {
    let mut asked = plan.calls.iter().filter(|call| call.needs_validation);
    let (Some(only), None) = (asked.next(), asked.next()) else {
        return None;
    };
    if !is_link(&only.call) {
        return None;
    }
    let account = account(&only.call).ok()?;
    known
        .service(&account)
        .map(|server| server.entry.link.action.clone())
}

#[cfg(test)]
mod tests;
