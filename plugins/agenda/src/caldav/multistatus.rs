//! A `CalDAV` server's `multistatus` answer (RFC 4918 13, RFC 4791 7.8):
//! the `calendar-data` of each resource it found, read with its namespaces
//! whatever prefixes the server chose.

use quick_xml::NsReader;
use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::{BytesRef, Event};
use quick_xml::name::{Namespace, ResolveResult};

/// The `WebDAV` namespace.
const DAV: &str = "DAV:";
/// The `CalDAV` namespace.
const CALDAV: &str = "urn:ietf:params:xml:ns:caldav";
/// The deepest nesting read: a `multistatus` is five levels deep.
const MAX_DEPTH: usize = 32;

/// Why an answer could not be read; never its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Unreadable(pub(crate) &'static str);

/// One element on the path from the root.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Element {
    Status,
    CalendarData,
    Propstat,
    Other,
}

/// The `calendar-data` of each `propstat` whose status is 200.
///
/// # Errors
///
/// [`Unreadable`] when the answer is not well-formed XML.
pub(crate) fn calendars(xml: &str) -> Result<Vec<String>, Unreadable> {
    let mut reader = NsReader::from_str(xml);
    let mut path: Vec<Element> = Vec::new();
    let mut found = Vec::new();
    let mut status = String::new();
    let mut data = String::new();
    loop {
        let (namespace, event) = reader
            .read_resolved_event()
            .map_err(|_error| Unreadable("it is not well-formed XML"))?;
        let element = |local: &str| match (&namespace, local) {
            (ResolveResult::Bound(Namespace(DAV)), "status") => Element::Status,
            (ResolveResult::Bound(Namespace(DAV)), "propstat") => Element::Propstat,
            (ResolveResult::Bound(Namespace(CALDAV)), "calendar-data") => Element::CalendarData,
            _ => Element::Other,
        };
        match event {
            Event::Start(start) => {
                if path.len() >= MAX_DEPTH {
                    return Err(Unreadable("it is nested too deep"));
                }
                let element = element(start.local_name().as_ref());
                if element == Element::Propstat {
                    status.clear();
                    data.clear();
                }
                path.push(element);
            }
            Event::End(_end) => {
                if path.pop() == Some(Element::Propstat) {
                    let ok = status.split_whitespace().nth(1) == Some("200");
                    if ok && !data.trim().is_empty() {
                        found.push(std::mem::take(&mut data));
                    }
                }
            }
            Event::Text(text) => push(&path, &mut status, &mut data, &text.xml10_content()),
            Event::CData(text) => {
                push(&path, &mut status, &mut data, text.as_ref());
            }
            Event::GeneralRef(reference) => {
                let text = entity(&reference).ok_or(Unreadable("it holds an unknown entity"))?;
                push(&path, &mut status, &mut data, &text);
            }
            Event::Eof => break,
            Event::Empty(_)
            | Event::Comment(_)
            | Event::Decl(_)
            | Event::PI(_)
            | Event::DocType(_) => {}
        }
    }
    if !path.is_empty() {
        return Err(Unreadable("an element is left open"));
    }
    Ok(found)
}

/// Adds character data to the status or the calendar it belongs to.
fn push(path: &[Element], status: &mut String, data: &mut String, text: &str) {
    match path.last() {
        Some(Element::Status) => status.push_str(text),
        Some(Element::CalendarData) => data.push_str(text),
        _ => {}
    }
}

/// The text an entity reference stands for: one of XML's five, or a
/// character reference.
fn entity(reference: &BytesRef<'_>) -> Option<String> {
    let name: &str = reference.as_ref();
    let code = if let Some(hex) = name.strip_prefix("#x").or_else(|| name.strip_prefix("#X")) {
        u32::from_str_radix(hex, 16).ok()?
    } else if let Some(decimal) = name.strip_prefix('#') {
        decimal.parse::<u32>().ok()?
    } else {
        return resolve_predefined_entity(name).map(str::to_owned);
    };
    char::from_u32(code).map(String::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_calendars_of_the_resources_found_are_read_whatever_the_prefixes() {
        let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<multistatus xmlns="DAV:" xmlns:cal="urn:ietf:params:xml:ns:caldav">
  <response>
    <href>/cal/a.ics</href>
    <propstat>
      <prop><getetag>"1"</getetag><cal:calendar-data>BEGIN:VCALENDAR&#13;
SUMMARY:Lunch &amp; talk&#13;
END:VCALENDAR&#13;
</cal:calendar-data></prop>
      <status>HTTP/1.1 200 OK</status>
    </propstat>
  </response>
  <response>
    <href>/cal/b.ics</href>
    <propstat>
      <prop><cal:calendar-data><![CDATA[BEGIN:VCALENDAR
END:VCALENDAR
]]></cal:calendar-data></prop>
      <status>HTTP/1.1 200 OK</status>
    </propstat>
    <propstat>
      <prop><cal:calendar-data>ignored</cal:calendar-data></prop>
      <status>HTTP/1.1 404 Not Found</status>
    </propstat>
  </response>
</multistatus>"#;
        let found = calendars(xml).unwrap();
        assert_eq!(found.len(), 2);
        assert!(found[0].contains("Lunch & talk"), "{:?}", found[0]);
        assert!(found[1].starts_with("BEGIN:VCALENDAR"));
    }

    #[test]
    fn data_in_another_namespace_is_not_a_calendar() {
        let xml = r#"<d:multistatus xmlns:d="DAV:" xmlns:x="urn:example"><d:response><d:propstat>
<d:prop><x:calendar-data>BEGIN:VCALENDAR</x:calendar-data></d:prop><d:status>HTTP/1.1 200 OK</d:status>
</d:propstat></d:response></d:multistatus>"#;
        assert_eq!(calendars(xml).unwrap(), Vec::<String>::new());
    }

    #[test]
    fn a_broken_answer_is_refused() {
        assert!(calendars("<d:multistatus xmlns:d=\"DAV:\"><d:response>").is_err());
    }
}
