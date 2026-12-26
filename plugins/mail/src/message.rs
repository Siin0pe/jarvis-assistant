//! A mail's bytes read into a [`Mail`]: MIME, encoded headers and
//! character sets decoded by `mail-parser`, the HTML of a mail without a
//! plain text part turned into text.

use mail_parser::{Address, HeaderValue, Message, MessageParser};

use crate::mailbox::Mail;

/// Reads `raw`, the whole mail or its headers only, into a [`Mail`] of
/// `folder` with this UID; the text is kept when `with_text`. Bytes that
/// are not a mail give a mail with empty fields: a server's odd mail never
/// stops a listing.
pub(crate) fn read(folder: &str, uid: u32, seen: bool, raw: &[u8], with_text: bool) -> Mail {
    let parser = MessageParser::default();
    let parsed = if with_text {
        parser.parse(raw)
    } else {
        parser.parse_headers(raw)
    };
    let Some(message) = parsed else {
        return Mail {
            folder: folder.to_owned(),
            uid,
            seen,
            ..Mail::default()
        };
    };
    let message_id = message.message_id().map(bare);
    let root = first_id(message.references())
        .or_else(|| first_id(message.in_reply_to()))
        .or_else(|| message_id.clone());
    Mail {
        folder: folder.to_owned(),
        uid,
        seen,
        from: message.from().map(people).unwrap_or_default(),
        to: message.to().map(people).unwrap_or_default(),
        cc: message.cc().map(people).unwrap_or_default(),
        reply_to: message.reply_to().map(people).unwrap_or_default(),
        date: message
            .date()
            .map(mail_parser::DateTime::to_rfc3339)
            .unwrap_or_default(),
        timestamp: message.date().map(mail_parser::DateTime::to_timestamp),
        subject: message.subject().unwrap_or_default().to_owned(),
        message_id,
        root,
        references: ids(message.references()),
        text: with_text.then(|| text(&message)),
    }
}

/// The mail's body as plain text: its text parts, else its HTML as text.
fn text(message: &Message<'_>) -> String {
    let mut parts = Vec::new();
    let mut index = 0;
    while let Some(part) = message.body_text(index) {
        parts.push(part.into_owned());
        index += 1;
    }
    parts.join("\n")
}

/// `Name <address>` for each person, comma separated.
fn people(address: &Address<'_>) -> String {
    address
        .iter()
        .map(|person| match (person.name(), person.address()) {
            (Some(name), Some(address)) => format!("{name} <{address}>"),
            (Some(name), None) => name.to_owned(),
            (None, Some(address)) => address.to_owned(),
            (None, None) => String::new(),
        })
        .filter(|person| !person.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

/// The first message id of a header that lists them.
fn first_id(value: &HeaderValue<'_>) -> Option<String> {
    match value {
        HeaderValue::Text(id) => Some(bare(id)),
        HeaderValue::TextList(ids) => ids.first().map(|id| bare(id)),
        _ => None,
    }
}

/// Every message id of a header that lists them.
fn ids(value: &HeaderValue<'_>) -> Vec<String> {
    match value {
        HeaderValue::Text(id) => vec![bare(id)],
        HeaderValue::TextList(ids) => ids.iter().map(|id| bare(id)).collect(),
        _ => Vec::new(),
    }
}

/// A message id without spaces or angle brackets.
fn bare(id: &str) -> String {
    id.trim()
        .trim_start_matches('<')
        .trim_end_matches('>')
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const REPLY: &[u8] = b"From: =?UTF-8?Q?Ana=C3=AFs?= <anais@example.org>\r\n\
To: Paul <paul@example.org>, team@example.org\r\n\
Cc: lea@example.org\r\n\
Reply-To: equipe@example.org\r\n\
Subject: =?UTF-8?B?UmU6IFLDqXVuaW9u?=\r\n\
Date: Fri, 11 Dec 2026 09:30:00 +0100\r\n\
Message-ID: <reply-2@example.org>\r\n\
In-Reply-To: <reply-1@example.org>\r\n\
References: <root@example.org> <reply-1@example.org>\r\n\
Content-Type: text/plain; charset=utf-8\r\n\
Content-Transfer-Encoding: quoted-printable\r\n\
\r\n\
D'accord pour jeudi =C3=A0 10 h.\r\n";

    #[test]
    fn encoded_headers_and_the_body_are_decoded() {
        let mail = read("INBOX", 7, true, REPLY, true);
        assert_eq!(mail.from, "Anaïs <anais@example.org>");
        assert_eq!(mail.to, "Paul <paul@example.org>, team@example.org");
        assert_eq!(mail.cc, "lea@example.org");
        assert_eq!(mail.reply_to, "equipe@example.org");
        assert_eq!(mail.subject, "Re: Réunion");
        assert_eq!(mail.message_id.as_deref(), Some("reply-2@example.org"));
        assert_eq!(mail.root.as_deref(), Some("root@example.org"));
        assert_eq!(mail.references, ["root@example.org", "reply-1@example.org"]);
        assert_eq!(mail.date, "2026-12-11T09:30:00+01:00");
        assert!(mail.timestamp.is_some());
        assert_eq!(
            mail.text.as_deref().map(str::trim),
            Some("D'accord pour jeudi à 10 h.")
        );
    }

    #[test]
    fn headers_only_carry_no_text() {
        let mail = read("INBOX", 7, false, REPLY, false);
        assert_eq!(mail.subject, "Re: Réunion");
        assert_eq!(mail.text, None);
    }

    #[test]
    fn a_first_mail_is_its_own_root_and_html_is_read_as_text() {
        let raw = b"From: a@example.org\r\nMessage-ID: <first@example.org>\r\nContent-Type: text/html\r\n\r\n<p>Bonjour <b>Paul</b></p>\r\n";
        let mail = read("INBOX", 1, false, raw, true);
        assert_eq!(mail.root.as_deref(), Some("first@example.org"));
        assert!(
            mail.text
                .as_deref()
                .unwrap_or_default()
                .contains("Bonjour Paul"),
            "{mail:?}"
        );
    }
}
