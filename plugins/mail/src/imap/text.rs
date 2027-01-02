//! The strings a command carries: quoted strings (RFC 3501, section 4.3)
//! and folder names in modified UTF-7 (section 5.1.3).

use base64::Engine as _;
use base64::alphabet::IMAP_MUTF7;
use base64::engine::{GeneralPurpose, general_purpose::NO_PAD};

use crate::error::MailError;

/// Modified base64 of RFC 3501 section 5.1.3: `,` for `/`, no padding.
const MUTF7: GeneralPurpose = GeneralPurpose::new(&IMAP_MUTF7, NO_PAD);

/// `text` as a quoted string.
///
/// # Errors
///
/// [`MailError::Invalid`] when it holds a line break, a NUL or a character
/// outside ASCII, which a quoted string cannot carry.
pub(super) fn quoted(text: &str) -> Result<String, MailError> {
    if text
        .bytes()
        .any(|byte| byte == b'\r' || byte == b'\n' || byte == 0 || !byte.is_ascii())
    {
        return Err(MailError::Invalid(
            "a value sent to the mail server holds a line break or a character outside ASCII"
                .to_owned(),
        ));
    }
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        if c == '"' || c == '\\' {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    Ok(out)
}

/// A folder name as the server writes it.
pub(super) fn encode_folder(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut wide: Vec<u16> = Vec::new();
    let flush = |wide: &mut Vec<u16>, out: &mut String| {
        if wide.is_empty() {
            return;
        }
        let bytes: Vec<u8> = wide.iter().flat_map(|unit| unit.to_be_bytes()).collect();
        out.push('&');
        out.push_str(&MUTF7.encode(bytes));
        out.push('-');
        wide.clear();
    };
    for c in name.chars() {
        if (' '..='~').contains(&c) {
            flush(&mut wide, &mut out);
            if c == '&' {
                out.push_str("&-");
            } else {
                out.push(c);
            }
        } else {
            let mut units = [0u16; 2];
            wide.extend_from_slice(c.encode_utf16(&mut units));
        }
    }
    flush(&mut wide, &mut out);
    out
}

/// A folder name as the user reads it; a name that is not valid modified
/// UTF-7 is kept as the server wrote it.
pub(super) fn decode_folder(name: &str) -> String {
    // A copy: a name that does not decode is kept as it is.
    decode(name).unwrap_or_else(|| name.to_owned())
}

fn decode(name: &str) -> Option<String> {
    let mut out = String::with_capacity(name.len());
    let mut rest = name;
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let end = after.find('-')?;
        let encoded = &after[..end];
        if encoded.is_empty() {
            out.push('&');
        } else {
            let bytes = MUTF7.decode(encoded).ok()?;
            if bytes.len() % 2 != 0 {
                return None;
            }
            let units: Vec<u16> = bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| u16::from_be_bytes(*pair))
                .collect();
            out.push_str(&String::from_utf16(&units).ok()?);
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::{decode_folder, encode_folder, quoted};

    #[test]
    fn rfc_3501_examples_round_trip() {
        // RFC 3501 section 5.1.3's example, and a French name.
        let name = "~peter/mail/台北/日本語";
        assert_eq!(encode_folder(name), "~peter/mail/&U,BTFw-/&ZeVnLIqe-");
        assert_eq!(decode_folder("~peter/mail/&U,BTFw-/&ZeVnLIqe-"), name);
        assert_eq!(encode_folder("Reçus & envoyés"), "Re&AOc-us &- envoy&AOk-s");
        assert_eq!(decode_folder("Re&AOc-us &- envoy&AOk-s"), "Reçus & envoyés");
    }

    #[test]
    fn a_name_that_is_not_modified_utf7_is_kept() {
        assert_eq!(decode_folder("Bad&name"), "Bad&name");
        assert_eq!(decode_folder("Bad&!!-x"), "Bad&!!-x");
    }

    #[test]
    fn a_quoted_string_escapes_and_refuses_line_breaks() {
        assert_eq!(quoted(r#"a"b\c"#).unwrap(), r#""a\"b\\c""#);
        assert!(quoted("a\r\nb").is_err());
        assert!(quoted("é").is_err());
    }
}
