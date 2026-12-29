//! Outlook's tools as the model gets them, and the Graph requests they make
//! (ADR-0188). None sends, moves or deletes a mail. A recipient's argument is
//! named as the card reads it (`to`, `cc`, `bcc`, `subject`, `body`), not as
//! Graph does.

use jarvis_protocol::connection::outlook::{CREATE_DRAFT, GET_MESSAGE, SEARCH_MESSAGES};
use jarvis_protocol::{AccountAddress, ToolSpec};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::failure::MicrosoftError;
use super::graph::{Graph, GraphError};

/// The most mails one search gives, and how many when none is asked: Graph's
/// default page of messages
/// (<https://learn.microsoft.com/en-us/graph/api/user-list-messages>).
const PAGE_MESSAGES: u8 = 10;

/// What the list of mails reads of each.
const LISTED: &str = "id,subject,from,toRecipients,receivedDateTime,bodyPreview,isRead,isDraft";
/// What reading one mail reads.
const READ: &str = "subject,from,toRecipients,ccRecipients,receivedDateTime,body";

/// The tools, in the order of
/// [`OFFERED`](jarvis_protocol::connection::outlook::OFFERED).
pub(super) fn specs() -> Vec<ToolSpec> {
    let text = |description: &str| json!({ "type": "string", "description": description });
    let people = |description: &str| json!({ "type": "array", "items": { "type": "string" }, "description": description });
    let spec = |name: &str, description: &str, input_schema: Value| ToolSpec {
        name: name.to_owned(),
        description: description.to_owned(),
        input_schema,
    };
    vec![
        spec(
            SEARCH_MESSAGES,
            "Finds and lists the user's Outlook e-mails. Without `query`, the latest of the inbox. \
             Gives each e-mail's messageId, sender, subject, date and extract: often enough to \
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
                "properties": { "messageId": text("The e-mail's messageId.") },
                "required": ["messageId"],
            }),
        ),
        spec(
            CREATE_DRAFT,
            "Writes an e-mail into the user's Outlook drafts. It is not sent.",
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
            }),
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
struct Draft {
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
    to_recipients: Vec<Recipient>,
    cc_recipients: Vec<Recipient>,
    bcc_recipients: Vec<Recipient>,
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
    address: String,
}

/// Why a call gave nothing, in words the model reads.
pub(super) type Refusal = String;

fn arguments<T: DeserializeOwned>(arguments: &Value) -> Result<T, Refusal> {
    T::deserialize(arguments).map_err(|err| format!("Nothing was done: {err}."))
}

fn recipients(addresses: Vec<String>) -> Result<Vec<Recipient>, Refusal> {
    addresses
        .into_iter()
        .map(|address| match AccountAddress::parse(&address) {
            Some(_) => Ok(Recipient {
                email_address: Address { address },
            }),
            None => Err(format!(
                "Nothing was done: `{address}` is not one e-mail address."
            )),
        })
        .collect()
}

/// `query` as Graph's `$search` takes it: in double quotes, its own quotes
/// and backslashes escaped
/// (<https://learn.microsoft.com/en-us/graph/search-query-parameter>).
fn quoted(query: &str) -> String {
    format!("\"{}\"", query.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Runs the tool `name` with what the model gave.
pub(super) async fn run(graph: &Graph, name: &str, given: &Value) -> Result<String, Refusal> {
    match name {
        SEARCH_MESSAGES => search(graph, arguments(given)?).await,
        GET_MESSAGE => read(graph, &arguments(given)?).await,
        CREATE_DRAFT => draft(graph, arguments(given)?).await,
        _ => Err(format!("Nothing was done: there is no tool `{name}`.")),
    }
}

fn address(graph: &Graph, segments: &[&str]) -> Result<reqwest::Url, Refusal> {
    graph
        .address(segments)
        .ok_or_else(|| "Nothing was done: this is not an id of an e-mail.".to_owned())
}

async fn search(graph: &Graph, search: Search) -> Result<String, Refusal> {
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
                "messageId": mail["id"],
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

async fn read(graph: &Graph, read: &Read) -> Result<String, Refusal> {
    let mut url = address(graph, &["me", "messages", &read.message_id])?;
    url.query_pairs_mut().append_pair("$select", READ);
    let mail = graph
        .send(|http| {
            http.get(url.clone())
                .header("Prefer", "outlook.body-content-type=\"text\"")
        })
        .await
        .map_err(|err| said(&err))?;
    Ok(json!({
        "messageId": read.message_id,
        "from": person(&mail["from"]),
        "to": people(&mail["toRecipients"]),
        "cc": people(&mail["ccRecipients"]),
        "subject": mail["subject"],
        "date": mail["receivedDateTime"],
        "body": mail["body"]["content"],
    })
    .to_string())
}

async fn draft(graph: &Graph, draft: Draft) -> Result<String, Refusal> {
    let message = NewMessage {
        subject: draft.subject,
        body: Body {
            content_type: "Text",
            content: draft.body,
        },
        to_recipients: recipients(draft.to)?,
        cc_recipients: recipients(draft.cc)?,
        bcc_recipients: recipients(draft.bcc)?,
    };
    let url = address(graph, &["me", "messages"])?;
    graph
        .send(|http| http.post(url.clone()).json(&message))
        .await
        .map_err(|err| said(&err))?;
    Ok("The e-mail is saved in the user's Outlook drafts. It was not sent.".to_owned())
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
        GraphError::Account(MicrosoftError::SignIn) => {
            "Outlook asks for a new sign-in: the user reconnects it in Fonctions.".to_owned()
        }
        GraphError::Account(_) | GraphError::NoAnswer => {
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
mod tests {
    use jarvis_protocol::connection::outlook::OFFERED;

    use super::*;

    #[test]
    fn the_tools_are_those_offered_and_their_arguments_are_strict() {
        let names: Vec<String> = specs().into_iter().map(|spec| spec.name).collect();
        assert_eq!(names, OFFERED);
        assert!(arguments::<Search>(&json!({ "folder": "junk" })).is_err());
        assert!(arguments::<Read>(&json!({ "messageId": "1", "raw": true })).is_err());
        assert!(arguments::<Draft>(&json!({ "subject": "s", "body": "b", "send": true })).is_err());
    }

    #[test]
    fn a_search_keeps_its_quotes_inside_its_quotes() {
        assert_eq!(quoted("from:paul"), "\"from:paul\"");
        assert_eq!(quoted(r#"a "b\ c"#), r#""a \"b\\ c""#);
    }

    #[test]
    fn a_recipient_is_one_address() {
        assert!(recipients(vec!["paul@example.com".to_owned()]).is_ok());
        for wrong in ["Paul", "a@example.com, b@example.com"] {
            assert!(recipients(vec![wrong.to_owned()]).is_err(), "{wrong}");
        }
    }
}
