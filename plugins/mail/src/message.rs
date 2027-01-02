//! A mail's bytes read into a [`Mail`]: MIME, encoded headers and
//! character sets decoded by `mail-parser`, the HTML of a mail without a
//! plain text part turned into text.

use mail_parser::{AddressList, Message, MessageParser, PartFlags};

use crate::mailbox::{Attachment, MAIL_BYTES, Mail};

/// The most bytes at the end of a part cut short that are not its content: a
/// line break, two hyphens and a boundary of 70 characters (RFC 2046, section
/// 5.1.1), itself cut. An encoded character cut in two is shorter.
const CUT_END_BYTES: usize = 2 + 2 + 70;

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
    let message_id = message.message_id().map(str::to_owned);
    let root = message
        .references()
        .and_then(|ids| ids.first())
        .or_else(|| message.in_reply_to()?.first())
        .map(str::to_owned)
        .or_else(|| message_id.clone());
    Mail {
        folder: folder.to_owned(),
        uid,
        seen,
        from: message.from().map_or_default(|list| people(&list)),
        to: message.to().map_or_default(|list| people(&list)),
        cc: message.cc().map_or_default(|list| people(&list)),
        reply_to: message.reply_to().map_or_default(|list| people(&list)),
        date: message.date().map_or_default(|date| date.to_rfc3339()),
        timestamp: message.date().map(|date| date.to_timestamp()),
        subject: message.subject().unwrap_or_default().to_owned(),
        message_id,
        root,
        references: message
            .references()
            .map_or_default(|ids| ids.iter().map(str::to_owned).collect()),
        text: with_text.then(|| message.text_bodies().collect::<Vec<_>>().join("\n")),
        attachments: if with_text {
            attachments(&message, cut)
        } else {
            Vec::new()
        },
        cut,
    }
}

/// The mail's attachments, with their decoded sizes from the bytes read: a
/// lower bound for one cut short, as the last one is in a mail that is `cut`.
fn attachments(message: &Message<'_>, cut: bool) -> Vec<Attachment> {
    let parts = message.attachments();
    let last = parts.len().checked_sub(1);
    parts
        .enumerate()
        .map(|(index, part)| {
            let cut =
                part.flags().contains(PartFlags::MISSING_DELIMITER) || (cut && Some(index) == last);
            let bytes = part.decoded_len();
            Attachment {
                name: part
                    .attachment_name()
                    .map(str::trim)
                    .filter(|name| !name.is_empty())
                    .map(str::to_owned),
                bytes: if cut {
                    bytes.saturating_sub(CUT_END_BYTES)
                } else {
                    bytes
                },
                cut,
            }
        })
        .collect()
}

/// `Name <address>` for each person, comma separated.
fn people(address: &AddressList<'_>) -> String {
    address
        .mailboxes()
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

#[cfg(test)]
mod tests {
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;

    use super::{Attachment, MAIL_BYTES, read};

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
    fn a_quoted_printable_attachment_is_counted_decoded_and_marked_when_cut() {
        let mail = |body: &str| {
            let raw = format!(
                "From: a@example.org\r\n\
                 MIME-Version: 1.0\r\n\
                 Content-Type: multipart/mixed; boundary=\"mix\"\r\n\
                 \r\n\
                 --mix\r\n\
                 Content-Type: text/csv\r\n\
                 Content-Disposition: attachment; filename=\"notes.csv\"\r\n\
                 Content-Transfer-Encoding: quoted-printable\r\n\
                 \r\n\
                 {body}"
            );
            let mail = read("INBOX", 5, false, raw.as_bytes(), true);
            (mail.attachments[0].bytes, mail.attachments[0].cut)
        };
        // The spaces that end a line and a soft line break are not content.
        assert_eq!(mail("abc   \r\n=41\r\n--mix--\r\n"), (6, false));
        assert_eq!(mail("soft=\r\nbreak\r\n--mix--\r\n"), (9, false));
        // Cut in an escape or in the boundary: never more than its real size.
        let text = "a".repeat(200);
        for end in ["", "=", "=4", "\r\n--mi"] {
            let (bytes, cut) = mail(&format!("{text}{end}"));
            assert!(cut && (100..=200).contains(&bytes), "{end:?}: {bytes}");
        }
    }

    #[test]
    fn a_message_id_is_read_without_brackets_or_spaces() {
        for id in ["<a@b.example>", " < a@b.example > ", "a@b.example"] {
            let raw = format!("From: a@example.org\r\nMessage-ID: {id}\r\n\r\n");
            let mail = read("INBOX", 1, false, raw.as_bytes(), false);
            assert_eq!(mail.message_id.as_deref(), Some("a@b.example"), "{id:?}");
        }
    }
}
