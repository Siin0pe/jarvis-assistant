//! Outlook's tools as the model gets them, and the Graph requests they make
//! (ADR-0238). None moves or deletes a mail, and only `outlook_send_message`
//! sends one, after its card (ADR-0239). A recipient's argument is
//! named as the card reads it (`to`, `cc`, `bcc`, `subject`, `body`), not as
//! Graph does.

use std::time::Duration;

use jarvis_protocol::{AccountAddress, ToolSpec};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::aliases::Aliases;
use crate::graph::{Graph, GraphError, StatusCode, Url};
use crate::names::{CREATE_DRAFT, GET_MESSAGE, OutlookTool, SEARCH_MESSAGES, SEND_MESSAGE};

/// The most mails one search gives, and how many when none is asked: Graph's
/// default page of messages
/// (<https://learn.microsoft.com/en-us/graph/api/user-list-messages>).
const PAGE_MESSAGES: u8 = 10;

/// The most a sending waits for Microsoft: a tool's time (30 s, spec §6.2)
/// less a margin, so that « may have been sent » arrives before the core gives
/// up on the call, as the mail plugin does.
pub(crate) const SEND_LIMIT: Duration = Duration::from_secs(27);

/// What the model reads of a mail that may have left.
pub(crate) const MAYBE_SENT: &str = "The e-mail may have been sent: Outlook did not confirm it. \
     Do not send it again: tell the user, who can look in the sent items.";

/// What the list of mails reads of each.
const LISTED: &str = "id,subject,from,toRecipients,receivedDateTime,bodyPreview,isRead,isDraft";
/// What reading one mail reads.
const READ: &str = "subject,from,toRecipients,ccRecipients,receivedDateTime,body";

/// The tools, in the order of `OFFERED`.
pub(crate) fn specs() -> Vec<ToolSpec> {
    let text = |description: &str| json!({ "type": "string", "description": description });
    let people = |description: &str| json!({ "type": "array", "items": { "type": "string" }, "description": description });
    let spec = |name: &str, description: &str, input_schema: Value| ToolSpec {
        name: name.to_owned(),
        description: description.to_owned(),
        input_schema,
    };
    // What a mail to write holds, sent or kept as a draft.
    let mail = || {
        json!({
            "type": "object",
            "properties": {
                "to": people("The recipients' e-mail addresses."),
                "cc": people("The copies' e-mail addresses."),
                "bcc": people("The hidden copies' e-mail addresses."),
                "subject": text("The subject."),
                "body": text("The whole text, plain text, no Markdown."),
            },
            "required": ["subject", "body"],
        })
    };
    vec![
        spec(
            SEARCH_MESSAGES,
            "Finds and lists the user's Outlook e-mails. Without `query`, the latest of the inbox. \
             Gives each e-mail's id, sender, subject, date and extract: often enough to \
             answer.",
            json!({
                "type": "object",
                "properties": {
                    "query": text("Outlook search words, e.g. invoice, from:paul, subject:budget."),
                    "count": { "type": "integer", "minimum": 1, "maximum": PAGE_MESSAGES },
                },
            }),
        ),
        spec(
            GET_MESSAGE,
            "Reads the whole text of one Outlook e-mail, by its id. The id comes from \
             outlook_search_messages: load and call it first. Never ask the user for an id.",
            json!({
                "type": "object",
                "properties": { "messageId": text("The e-mail's id, as outlook_search_messages gave it.") },
                "required": ["messageId"],
            }),
        ),
        spec(
            CREATE_DRAFT,
            "Writes an e-mail into the user's Outlook drafts. It is not sent.",
            mail(),
        ),
        spec(
            SEND_MESSAGE,
            "Sends an e-mail from the user's Outlook mailbox, once they confirm it. Call it \
             only when the user asks to send one.",
            mail(),
        ),
    ]
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Search {
    query: Option<String>,
    count: Option<u8>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Read {
    message_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Mail {
    #[serde(default)]
    to: Vec<String>,
    #[serde(default)]
    cc: Vec<String>,
    #[serde(default)]
    bcc: Vec<String>,
    subject: String,
    body: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct NewMessage {
    subject: String,
    body: Body,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    to_recipients: Vec<Recipient>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    cc_recipients: Vec<Recipient>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    bcc_recipients: Vec<Recipient>,
}

/// The body of `sendMail`, which keeps the mail in the sent items by default
/// (<https://learn.microsoft.com/en-us/graph/api/user-sendmail>).
#[derive(Serialize)]
struct Sending {
    message: NewMessage,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Body {
    content_type: &'static str,
    content: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Recipient {
    email_address: Address,
}

#[derive(Serialize)]
struct Address {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    address: String,
}

/// Why a call gave nothing, in words the model reads.
pub(crate) type Refusal = String;

fn arguments<T: DeserializeOwned>(arguments: &Value) -> Result<T, Refusal> {
    // serde's message is left out: it quotes the value, and the guard on
    // made-up addresses reads tool results as a source.
    T::deserialize(arguments).map_err(|_quotes_the_value| {
        "Nothing was done: an argument is missing, unknown or of the wrong type.".to_owned()
    })
}

/// The recipients of `field`. A refusal names the position and never the
/// value, which would then count as an address a tool gave.
fn recipients(field: &str, given: &[String]) -> Result<Vec<Recipient>, Refusal> {
    given
        .iter()
        .enumerate()
        .map(|(index, text)| {
            recipient(text).ok_or_else(|| {
                format!(
                    "Nothing was done: item {} of `{field}` is not one e-mail address.",
                    index + 1
                )
            })
        })
        .collect()
}

/// One person, as an address or as « Alex <alex@example.com> », the form the
/// results give.
fn recipient(text: &str) -> Option<Recipient> {
    let text = text.trim();
    let (name, address) = match text
        .strip_suffix('>')
        .and_then(|text| text.rsplit_once('<'))
    {
        Some((name, address)) => (name.trim(), address),
        None => ("", text),
    };
    // Some senders' name is their own address, in another case or in quotes.
    let name = if name.trim_matches(['\'', '"']).eq_ignore_ascii_case(address) {
        ""
    } else {
        name
    };
    // A second person in the name would be left out without a word.
    if name.contains(['<', '>', '@']) {
        return None;
    }
    AccountAddress::parse(address)?;
    Some(Recipient {
        email_address: Address {
            name: (!name.is_empty()).then(|| name.to_owned()),
            address: address.to_owned(),
        },
    })
}

/// `query` as Graph's `$search` takes it: in double quotes, its own quotes
/// and backslashes escaped
/// (<https://learn.microsoft.com/en-us/graph/search-query-parameter>).
fn quoted(query: &str) -> String {
    format!("\"{}\"", query.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Runs the tool `name` with what the model gave.
pub(crate) async fn run(
    graph: &Graph,
    aliases: &Aliases,
    tool: OutlookTool,
    given: &Value,
) -> Result<String, Refusal> {
    match tool {
        OutlookTool::SearchMessages => search(graph, aliases, arguments(given)?).await,
        OutlookTool::GetMessage => read(graph, aliases, &arguments(given)?).await,
        OutlookTool::CreateDraft => draft(graph, arguments(given)?).await,
        OutlookTool::SendMessage => send(graph, arguments(given)?).await,
        OutlookTool::ListEvents
        | OutlookTool::GetEvent
        | OutlookTool::CreateEvent
        | OutlookTool::UpdateEvent => Err(format!(
            "Nothing was done: there is no tool `{}`.",
            tool.name()
        )),
    }
}

fn address(graph: &Graph, segments: &[&str]) -> Result<Url, Refusal> {
    graph
        .address(segments)
        .ok_or_else(|| "Nothing was done: this is not an id of an e-mail.".to_owned())
}

async fn search(graph: &Graph, aliases: &Aliases, search: Search) -> Result<String, Refusal> {
    let top = search
        .count
        .unwrap_or(PAGE_MESSAGES)
        .clamp(1, PAGE_MESSAGES);
    let query = search.query.filter(|query| !query.trim().is_empty());
    // A search goes through every folder, sorted by date by Graph, which
    // takes no order with it.
    let segments: &[&str] = match query {
        Some(_) => &["me", "messages"],
        None => &["me", "mailFolders", "inbox", "messages"],
    };
    let mut url = address(graph, segments)?;
    {
        let mut pairs = url.query_pairs_mut();
        pairs.append_pair("$select", LISTED);
        pairs.append_pair("$top", &top.to_string());
        match &query {
            Some(query) => pairs.append_pair("$search", &quoted(query)),
            None => pairs.append_pair("$orderby", "receivedDateTime desc"),
        };
    }
    let answer = graph
        .send(|http| http.get(url.clone()))
        .await
        .map_err(|err| said(&err))?;
    let Some(found) = answer["value"].as_array() else {
        return Err("Outlook gave an answer Jarvis cannot read.".to_owned());
    };
    let mails: Vec<Value> = found
        .iter()
        .map(|mail| {
            json!({
                "id": mail["id"].as_str().map(|id| aliases.of(id)),
                "from": person(&mail["from"]),
                "to": people(&mail["toRecipients"]),
                "subject": mail["subject"],
                "date": mail["receivedDateTime"],
                "extract": mail["bodyPreview"],
                "unread": mail["isRead"] == Value::Bool(false),
                "draft": mail["isDraft"] == Value::Bool(true),
            })
        })
        .collect();
    Ok(json!({ "emails": mails }).to_string())
}

async fn read(graph: &Graph, aliases: &Aliases, read: &Read) -> Result<String, Refusal> {
    let graph_id = aliases.graph_id(&read.message_id).ok_or_else(|| {
        "Nothing was done: list the e-mails with outlook_search_messages, then use an id it \
         gave."
            .to_owned()
    })?;
    let mut url = address(graph, &["me", "messages", &graph_id])?;
    url.query_pairs_mut().append_pair("$select", READ);
    let mail = graph
        .send(|http| {
            http.get(url.clone())
                .header("Prefer", "outlook.body-content-type=\"text\"")
        })
        .await
        .map_err(|err| said(&err))?;
    Ok(json!({
        "id": read.message_id,
        "from": person(&mail["from"]),
        "to": people(&mail["toRecipients"]),
        "cc": people(&mail["ccRecipients"]),
        "subject": mail["subject"],
        "date": mail["receivedDateTime"],
        "body": mail["body"]["content"],
    })
    .to_string())
}

fn message(mail: Mail) -> Result<NewMessage, Refusal> {
    Ok(NewMessage {
        subject: mail.subject,
        body: Body {
            content_type: "Text",
            content: mail.body,
        },
        to_recipients: recipients("to", &mail.to)?,
        cc_recipients: recipients("cc", &mail.cc)?,
        bcc_recipients: recipients("bcc", &mail.bcc)?,
    })
}

async fn draft(graph: &Graph, draft: Mail) -> Result<String, Refusal> {
    let message = message(draft)?;
    let url = address(graph, &["me", "messages"])?;
    // The status says the draft is saved: a lost body must not ask for a second.
    graph
        .request(|http| http.post(url.clone()).json(&message))
        .await
        .map_err(|err| said(&err))?;
    Ok("The e-mail is saved in the user's Outlook drafts. It was not sent.".to_owned())
}

async fn send(graph: &Graph, mail: Mail) -> Result<String, Refusal> {
    if mail.to.is_empty() && mail.cc.is_empty() && mail.bcc.is_empty() {
        return Err("Nothing was done: the e-mail has no recipient.".to_owned());
    }
    let sending = Sending {
        message: message(mail)?,
    };
    let url = address(graph, &["me", "sendMail"])?;
    let answered = tokio::time::timeout(
        SEND_LIMIT,
        graph.request(|http| http.post(url.clone()).json(&sending)),
    )
    .await;
    match answered {
        Ok(Ok(_accepted)) => Ok("Outlook took the e-mail and sends it.".to_owned()),
        Ok(Err(err)) if never_left(&err) => Err(format!("The e-mail was not sent. {}", said(&err))),
        Ok(Err(err)) => {
            tracing::warn!(error = %err, "an Outlook sending was not confirmed");
            Err(MAYBE_SENT.to_owned())
        }
        Err(_elapsed) => {
            tracing::warn!("an Outlook sending got no answer in time");
            Err(MAYBE_SENT.to_owned())
        }
    }
}

/// Whether a failed sending surely sent nothing: no token was had, or Graph
/// refused the request. A server's error or a lost answer may follow a mail
/// that left.
pub(crate) fn never_left(err: &GraphError) -> bool {
    match err {
        GraphError::Status(status) => {
            status.is_redirection()
                || (status.is_client_error() && *status != StatusCode::REQUEST_TIMEOUT)
        }
        GraphError::NoAnswer => false,
    }
}

/// A Graph recipient on one line: its name and address.
fn person(recipient: &Value) -> Option<String> {
    let address = &recipient["emailAddress"];
    match (address["name"].as_str(), address["address"].as_str()) {
        (Some(name), Some(address)) if name != address => Some(format!("{name} <{address}>")),
        (_, Some(address)) => Some(address.to_owned()),
        (name, None) => name.map(str::to_owned),
    }
}

fn people(recipients: &Value) -> Vec<String> {
    recipients
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(person)
        .collect()
}

/// What the model reads of a failed request.
fn said(err: &GraphError) -> Refusal {
    match err {
        GraphError::NoAnswer => {
            tracing::warn!(error = %err, "an Outlook request failed");
            "Outlook could not be reached.".to_owned()
        }
        GraphError::Status(status) => {
            tracing::warn!(error = %err, "an Outlook request failed");
            format!("Outlook refused the request (status {}).", status.as_u16())
        }
    }
}

#[cfg(test)]
mod tests;
