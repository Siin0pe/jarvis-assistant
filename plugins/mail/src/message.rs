//! A mail's bytes read into a [`Mail`]: MIME, encoded headers and
//! character sets decoded by `mail-parser`, the HTML of a mail without a
//! plain text part turned into text.

use mail_parser::{Address, HeaderValue, Message, MessageParser, MessagePart, MimeHeaders};

use crate::mailbox::{Attachment, MAIL_BYTES, Mail};

/// Reads `raw`, the whole mail or its headers only, into a [`Mail`] of
/// `folder` with this UID; the text and attachments are kept when
/// `with_text`. Bytes that are not a mail give a mail with empty fields: a
/// server's odd mail never stops a listing.
pub(crate) fn read(folder: &str, uid: u32, seen: bool, raw: &[u8], with_text: bool) -> Mail {
    let cut = with_text && raw.len() >= MAIL_BYTES;
    let parser = MessageParser::default();
    let parsed = if with_text {
        parser.parse(raw)
    } else {
        parser.parse_headers(raw)
    };
    let Some(message) = parsed else {
        return Mail {
            // Copies, here and below: each message owns its folder.
            folder: folder.to_owned(),
            uid,
            seen,
            cut,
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
        from: message.from().map_or_default(people),
        to: message.to().map_or_default(people),
        cc: message.cc().map_or_default(people),
        reply_to: message.reply_to().map_or_default(people),
        date: message
            .date()
            .map_or_default(mail_parser::DateTime::to_rfc3339),
        timestamp: message.date().map(mail_parser::DateTime::to_timestamp),
        subject: message.subject().unwrap_or_default().to_owned(),
        message_id,
        root,
        references: ids(message.references()),
        text: with_text.then(|| text(&message)),
        attachments: if with_text {
            attachments(&message, cut)
        } else {
            Vec::new()
        },
        cut,
    }
}

/// The mail's attachments, with their decoded sizes from the bytes read.
/// When `cut` is true, the last attachment read may have been cut short.
fn attachments(message: &Message<'_>, cut: bool) -> Vec<Attachment> {
    let mut list: Vec<Attachment> = message
        .attachments()
        .map(|part| Attachment {
            name: part
                .attachment_name()
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .map(str::to_owned),
            bytes: decoded_len(part),
            cut: part.is_encoding_problem,
        })
        .collect();
    if cut && let Some(last) = list.last_mut() {
        last.cut = true;
    }
    list
}

/// The decoded length of `part` from the bytes read. When a multipart mail is
/// cut before a closing boundary, `mail-parser` falls back to keeping the raw
/// encoded bytes of that part, decoded as a lossy string, and sets
/// `is_encoding_problem`: count the decoded bytes of that prefix so the lower
/// bound never exceeds the real size.
fn decoded_len(part: &MessagePart<'_>) -> usize {
    if !part.is_encoding_problem {
        return part.len();
    }
    let encoding = part.content_transfer_encoding().map(str::trim);
    if encoding.is_some_and(|name| name.eq_ignore_ascii_case("base64")) {
        let digits = part
            .contents()
            .iter()
            .filter(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/'))
            .count();
        (digits / 4) * 3 + ((digits % 4) * 3) / 4
    } else if encoding.is_some_and(|name| name.eq_ignore_ascii_case("quoted-printable")) {
        quoted_printable_len(part.contents())
    } else {
        // The part's body is a lossy string after the cut (one invalid byte
        // can grow to three), so its byte count overstates the size; the raw
        // offset range is the lower bound.
        usize::try_from(part.offset_end.saturating_sub(part.offset_body)).unwrap_or(usize::MAX)
    }
}

/// The decoded byte count of a quoted-printable prefix, never more than the
/// decoder emits: trailing whitespace before a line break is dropped, and a
/// malformed or cut escape ends the count.
fn quoted_printable_len(raw: &[u8]) -> usize {
    let mut count = 0;
    let mut pending_spaces = 0;
    let mut index = 0;
    while let Some(&byte) = raw.get(index) {
        match byte {
            b'=' => {
                if raw.get(index + 1) == Some(&b'\r') && raw.get(index + 2) == Some(&b'\n') {
                    index += 3;
                } else if raw.get(index + 1) == Some(&b'\n') {
                    index += 2;
                } else if raw.get(index + 1).is_some_and(u8::is_ascii_hexdigit)
                    && raw.get(index + 2).is_some_and(u8::is_ascii_hexdigit)
                {
                    count += 1 + pending_spaces;
                    pending_spaces = 0;
                    index += 3;
                } else {
                    break;
                }
            }
            b' ' | b'\t' => {
                pending_spaces += 1;
                index += 1;
            }
            b'\r' => index += 1,
            b'\n' => {
                count += if index > 0 && raw[index - 1] == b'\r' {
                    2
                } else {
                    1
                };
                pending_spaces = 0;
                index += 1;
            }
            _ => {
                count += 1 + pending_spaces;
                pending_spaces = 0;
                index += 1;
            }
        }
    }
    count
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
            // A copy: the list of people is owned.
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
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;

    use super::{Attachment, MAIL_BYTES, quoted_printable_len, read};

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

    #[test]
    fn attachments_are_read_with_their_names_and_decoded_sizes() {
        let pdf = STANDARD.encode(vec![b'a'; 120]);
        let unnamed = STANDARD.encode(vec![b'b'; 50]);
        let raw = format!(
            "From: a@example.org\r\n\
             Subject: Pieces\r\n\
             MIME-Version: 1.0\r\n\
             Content-Type: multipart/mixed; boundary=\"mix\"\r\n\
             \r\n\
             --mix\r\n\
             Content-Type: text/plain; charset=utf-8\r\n\
             \r\n\
             Voici les pieces.\r\n\
             --mix\r\n\
             Content-Type: application/pdf; name=\"facture.pdf\"\r\n\
             Content-Disposition: attachment; filename=\"facture.pdf\"\r\n\
             Content-Transfer-Encoding: base64\r\n\
             \r\n\
             {pdf}\r\n\
             --mix\r\n\
             Content-Type: application/octet-stream\r\n\
             Content-Disposition: attachment\r\n\
             Content-Transfer-Encoding: base64\r\n\
             \r\n\
             {unnamed}\r\n\
             --mix--\r\n"
        );
        let mail = read("INBOX", 3, false, raw.as_bytes(), true);
        assert!(!mail.cut);
        assert_eq!(
            mail.attachments,
            [
                Attachment {
                    name: Some("facture.pdf".to_owned()),
                    bytes: 120,
                    cut: false,
                },
                Attachment {
                    name: None,
                    bytes: 50,
                    cut: false,
                },
            ]
        );
        let headers = read("INBOX", 3, false, raw.as_bytes(), false);
        assert_eq!(headers.attachments, Vec::<Attachment>::new());
        assert!(!headers.cut);
    }

    #[test]
    fn a_mail_cut_inside_an_attachment_marks_it_and_counts_decoded_bytes() {
        let first = STANDARD.encode(vec![b'a'; 100]);
        let second = STANDARD.encode(vec![b'b'; 300_000]);
        let full = format!(
            "From: a@example.org\r\n\
             Subject: Gros mail\r\n\
             MIME-Version: 1.0\r\n\
             Content-Type: multipart/mixed; boundary=\"mix\"\r\n\
             \r\n\
             --mix\r\n\
             Content-Type: text/plain; charset=utf-8\r\n\
             \r\n\
             Bonjour.\r\n\
             --mix\r\n\
             Content-Type: application/pdf\r\n\
             Content-Disposition: attachment; filename=\"facture.pdf\"\r\n\
             Content-Transfer-Encoding: base64\r\n\
             \r\n\
             {first}\r\n\
             --mix\r\n\
             Content-Type: application/pdf\r\n\
             Content-Disposition: attachment; filename=\"annexe.pdf\"\r\n\
             Content-Transfer-Encoding: base64\r\n\
             \r\n\
             {second}\r\n\
             --mix--\r\n"
        );
        let truncated = &full.as_bytes()[..MAIL_BYTES];
        let mail = read("INBOX", 9, false, truncated, true);
        assert!(mail.cut);
        assert_eq!(mail.attachments.len(), 2, "{:?}", mail.attachments);
        assert_eq!(
            mail.attachments[0],
            Attachment {
                name: Some("facture.pdf".to_owned()),
                bytes: 100,
                cut: false,
            }
        );
        assert_eq!(mail.attachments[1].name.as_deref(), Some("annexe.pdf"));
        assert!(mail.attachments[1].cut);
        assert!(
            (180_000..210_000).contains(&mail.attachments[1].bytes),
            "decoded prefix size expected around 196 KiB, got {}",
            mail.attachments[1].bytes
        );
    }

    #[test]
    fn a_mail_cut_inside_a_binary_attachment_reports_a_lower_bound() {
        let mut raw = b"From: a@example.org\r\n\
                        Subject: Binaire\r\n\
                        MIME-Version: 1.0\r\n\
                        Content-Type: multipart/mixed; boundary=\"mix\"\r\n\
                        \r\n\
                        --mix\r\n\
                        Content-Type: text/plain; charset=utf-8\r\n\
                        \r\n\
                        Bonjour.\r\n\
                        --mix\r\n\
                        Content-Type: application/octet-stream; name=\"photo.bin\"\r\n\
                        Content-Disposition: attachment; filename=\"photo.bin\"\r\n\
                        Content-Transfer-Encoding: 8bit\r\n\
                        \r\n"
            .to_vec();
        raw.extend(vec![0xFF_u8; 300_000]);
        raw.extend_from_slice(b"\r\n--mix--\r\n");
        let mail = read("INBOX", 4, false, &raw[..MAIL_BYTES], true);
        assert!(mail.cut);
        assert_eq!(mail.attachments.len(), 1, "{:?}", mail.attachments);
        let attachment = &mail.attachments[0];
        assert_eq!(attachment.name.as_deref(), Some("photo.bin"));
        assert!(attachment.cut);
        assert!(
            attachment.bytes <= MAIL_BYTES,
            "decoded lower bound overstated: {}",
            attachment.bytes
        );
        assert!(attachment.bytes > 250_000, "got {}", attachment.bytes);
    }

    #[test]
    fn quoted_printable_size_never_counts_dropped_whitespace_or_cut_escapes() {
        assert_eq!(quoted_printable_len(b"abc   \n=41"), 5);
        assert_eq!(quoted_printable_len(b"soft=\r\nbreak"), 9);
        assert_eq!(quoted_printable_len(b"cut=A"), 3);
    }
}
