//! The tool list the model reads.

use rmcp::model::Tool;
use serde_json::json;

use crate::names::AgendaTool;

/// The plugin's tools, with the schemas the model reads.
pub(crate) fn list() -> Vec<Tool> {
    let local = |example: &str| {
        json!({
            "type": "string",
            "description": format!("Local date and time, for example {example}.")
        })
    };
    let time_zone = || {
        json!({
            "type": "string",
            "description": "An IANA time zone, for example Europe/Paris; the system's when left out."
        })
    };
    vec![
        Tool::new(
            AgendaTool::List.name(),
            "List the events between two dates, from the local agenda and the CalDAV calendar, with each one's time in the user's zone. Compute the dates from the current date in the system prompt. A repeating event shows each occurrence.",
            rmcp::object!({
                "type": "object",
                "properties": {
                    "from": local("2026-12-10T00:00"),
                    "to": local("2026-12-11T00:00"),
                    "timeZone": time_zone()
                },
                "required": ["from", "to"],
                "additionalProperties": false
            }),
        ),
        Tool::new(
            AgendaTool::Create.name(),
            "Create an event. With attendees, the CalDAV server sends them an invitation: the user is asked first. Without a calendar named, the event goes to the CalDAV calendar when one is set, else to the local agenda. To be reminded of it aloud, nothing more is needed: the agenda says each event before it starts.",
            rmcp::object!({
                "type": "object",
                "properties": {
                    "title": { "type": "string", "description": "The event's title." },
                    "start": local("2026-12-10T09:00"),
                    "end": local("2026-12-10T10:00"),
                    "minutes": {
                        "type": "integer",
                        "minimum": 1,
                        "description": "How long it lasts when end is left out; 30 when both are left out."
                    },
                    "timeZone": time_zone(),
                    "location": { "type": "string", "description": "Where it takes place." },
                    "description": { "type": "string", "description": "What it is about." },
                    "attendees": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "The mail addresses of the people to invite. Only addresses the user gave."
                    },
                    "calendar": {
                        "type": "string",
                        "enum": ["caldav", "local"],
                        "description": "caldav (the user's CalDAV calendar) or local (Jarvis's own agenda)."
                    }
                },
                "required": ["title", "start"],
                "additionalProperties": false
            }),
        ),
        Tool::new(
            AgendaTool::FreeSlots.name(),
            "Find the free periods between two dates, inside the working hours, at least a given number of minutes long, from every calendar. Whole-day events count as free, as calendar applications show them.",
            rmcp::object!({
                "type": "object",
                "properties": {
                    "from": local("2026-12-10T00:00"),
                    "to": local("2026-12-17T00:00"),
                    "minutes": { "type": "integer", "minimum": 1, "description": "The length needed, in minutes." },
                    "dayStart": { "type": "string", "description": "The start of the working day, 08:00 when left out." },
                    "dayEnd": { "type": "string", "description": "The end of the working day, 17:00 when left out." },
                    "weekends": { "type": "boolean", "description": "Whether Saturday and Sunday count; false when left out." },
                    "timeZone": time_zone()
                },
                "required": ["from", "to", "minutes"],
                "additionalProperties": false
            }),
        ),
        Tool::new(
            AgendaTool::Import.name(),
            "Import a calendar file (.ics) the user names into the local agenda, as a copy: its events then show in agenda.list. The file is left as it is.",
            rmcp::object!({
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "The absolute path of the .ics file." }
                },
                "required": ["path"],
                "additionalProperties": false
            }),
        ),
    ]
}

#[cfg(test)]
mod order_tests {
    use super::list;
    use crate::names::AgendaTool;

    #[test]
    fn the_tools_served_are_every_name_in_order() {
        let served: Vec<String> = list().into_iter().map(|tool| tool.name.into()).collect();
        let named: Vec<&str> = AgendaTool::ALL.iter().map(AgendaTool::name).collect();
        assert_eq!(served, named);
    }
}
