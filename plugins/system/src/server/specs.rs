//! The tool names, descriptions and JSON schemas served by `jarvis.system`.

use jarvis_protocol_derive::WireName;
use rmcp::model::Tool;
use serde::Deserialize;
use serde_json::{Map, Value, json};

/// The tools of this plugin. Each name is written once, here: the list
/// served, the dispatch and the tests read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, WireName)]
#[wire_name(get = "name", from = "from_name", all = "ALL")]
pub(super) enum SystemTool {
    #[serde(rename = "system.time")]
    Time,
    #[serde(rename = "system.calculate")]
    Calculate,
    #[serde(rename = "system.duration")]
    Duration,
    #[serde(rename = "system.when")]
    When,
    #[serde(rename = "system.dates")]
    Dates,
    #[serde(rename = "system.disks")]
    Disks,
    #[serde(rename = "system.machine")]
    Machine,
    #[serde(rename = "system.programs")]
    Programs,
    #[serde(rename = "system.volume")]
    Volume,
    #[serde(rename = "system.set_volume")]
    SetVolume,
    #[serde(rename = "system.open_app")]
    OpenApp,
    #[serde(rename = "system.open_folder")]
    OpenFolder,
    #[serde(rename = "system.place_window")]
    PlaceWindow,
    #[serde(rename = "system.minimize_all")]
    MinimizeAll,
    #[serde(rename = "system.close_window")]
    CloseWindow,
}

/// The arguments a call may leave out.
const OPTIONAL: &[&str] = &[
    "timeZone",
    "pauseMinutes",
    "times",
    "perHour",
    "date",
    "add",
    "from",
];

/// A time in ISO 8601, `06:30`.
const TIME: &str = "^([01][0-9]|2[0-3]):[0-5][0-9]$";

/// A date in ISO 8601, `2027-07-14`.
const DATE: &str = "^[0-9]{4}-[0-9]{2}-[0-9]{2}$";

/// A duration in days or longer, in ISO 8601.
const DURATION: &str = "^-?P([0-9]+Y)?([0-9]+M)?([0-9]+W)?([0-9]+D)?$";

/// What the folder argument accepts, as the model reads it.
const PATH: &str = "An absolute path, taken as written. Never guess the user's folder.";

/// One tool, every argument of which is required but the [`OPTIONAL`] ones.
fn tool(name: &'static str, description: &'static str, properties: &Value) -> Tool {
    let required: Vec<&String> = properties
        .as_object()
        .into_iter()
        .flat_map(Map::keys)
        .filter(|name| !OPTIONAL.contains(&name.as_str()))
        .collect();
    let schema = rmcp::object!({
        "type": "object",
        "required": required,
        "properties": properties,
        "additionalProperties": false
    });
    Tool::new(name, description, schema)
}

/// What `system.duration` does and what it takes, as the model reads it.
fn duration_as_read() -> (&'static str, Value) {
    (
        "Give the time between two times of day, nights included, once and for several \
        days, and what they pay.",
        json!({
            "start": { "type": "string", "pattern": TIME },
            "end": { "type": "string", "pattern": TIME },
            "pauseMinutes": {
                "type": "integer",
                "minimum": 0,
                "description": "Minutes of pause to take away each time.",
            },
            "times": {
                "type": "integer",
                "minimum": 1,
                "description": "How many days or nights.",
            },
            "perHour": {
                "type": "number",
                "description": "What one hour pays, when the user gives it.",
            },
        }),
    )
}

/// What `system.when` does and what it takes, as the model reads it. `asked`
/// comes first: it keeps the model from taking the hour of getting up for the
/// start of the night.
fn when_as_read() -> (&'static str, Value) {
    (
        "Give the time something begins, or the time it ends, from the other one and how \
        long it lasts, past midnight too.",
        json!({
            "asked": {
                "type": "string",
                "enum": ["start", "end"],
                "description": "The one the user wants to know. Going to bed or leaving is a \
                                start, getting up or arriving an end.",
            },
            "known": {
                "type": "string",
                "pattern": TIME,
                "description": "The other one, the time of day the user gives.",
            },
            "lasts": {
                "type": "string",
                "pattern": TIME,
                "description": "Hours and minutes between them.",
            },
        }),
    )
}

/// What `system.dates` does and what it takes, as the model reads it. A date
/// and a duration in one field made the model guess a duration for a date the
/// user named.
fn dates_as_read() -> (&'static str, Value) {
    (
        "Read the calendar: the weekday a date falls on, a holiday or another well-known date \
        included, and the days until it or since it, from today or from another date; or the date \
        and weekday some days, weeks, months or years away.",
        json!({
            "date": {
                "type": "string",
                "pattern": DATE,
                "description": "The date the user names, like \"2027-07-14\". Today when left out.",
            },
            "add": {
                "type": "string",
                "pattern": DURATION,
                "description": "With no date named: how far it is, like \"P45D\", \"P2W\" or \
                                \"-P1M\".",
            },
            "from": {
                "type": "string",
                "pattern": DATE,
                "description": "The date to count from. Today when left out.",
            },
        }),
    )
}

/// What `system.place_window` does and what it takes, as the model reads it.
fn place_window_as_read() -> (&'static str, Value) {
    (
        "Move, minimize, maximize or restore the open window of another application, never \
        Jarvis's own, chosen by its id. The id comes from system.programs.",
        json!({
            "id": {
                "type": "string",
                "description": "The window's id from system.programs, like \"w1234\".",
            },
            "place": {
                "type": "string",
                "enum": [
                    "minimized",
                    "maximized",
                    "restored",
                    "left",
                    "right",
                    "other_screen",
                ],
                "description": "Where to put the window.",
            },
        }),
    )
}

/// What `system.close_window` does and what it takes, as the model reads it.
fn close_window_as_read() -> (&'static str, Value) {
    (
        "Ask the open window of another application, never Jarvis's own, to close, chosen \
        by its id. It never kills the application, which may still ask to save unsaved \
        work. The id comes from system.programs.",
        json!({
            "id": {
                "type": "string",
                "description": "The window's id from system.programs, like \"w5678\".",
            },
        }),
    )
}

/// All tools exposed by `jarvis.system`, in manifest order.
pub(super) fn tools() -> Vec<Tool> {
    SystemTool::ALL
        .into_iter()
        .map(|each| {
            let (description, properties) = match each {
                SystemTool::Time => (
                    "Give the date, time and weekday, here or in another city or country.",
                    json!({ "timeZone": {
                        "type": "string",
                        "description": "Only for another place: its IANA time zone.",
                    } }),
                ),
                SystemTool::Calculate => (
                    "Work out a calculation exactly: arithmetic, a percentage, a conversion \
                    of units, cups and spoons included. It knows no currency rate.",
                    json!({ "expression": {
                        "type": "string",
                        "description": "Numbers with a point and no space, signs and unit symbols only, \
                                        no words: \"1250 / 7\", \"2349 * 1.2\" to add 20%, \
                                        \"3 ft 5 in → cm\", \"437 km / (5 h) → km/h\", \
                                        \"20 °C → °F\", \"sin(30°)\", \"sqrt(16)\", \
                                        \"half a day\" as \"1/2 d\", cups and spoons as \
                                        cup_us, tbs_us, tsp_us, gallons, pints and fluid \
                                        ounces as gal_us, pt_us, foz_us, money as EUR, USD, GBP, \
                                        miles an hour as mi/h, \"882.03 / 6 → 0.01\" for two \
                                        decimals, \"0.375 → /\" for a fraction, \"16:45 + 3 h 10 min\" \
                                        a duration later.",
                    } }),
                ),
                SystemTool::Duration => duration_as_read(),
                SystemTool::When => when_as_read(),
                SystemTool::Dates => dates_as_read(),
                SystemTool::Disks => (
                    "Give each disk's free and total space.",
                    json!({}),
                ),
                SystemTool::Machine => (
                    "Give the system, the processor, the memory used and free, and the \
                    battery.",
                    json!({}),
                ),
                SystemTool::Programs => (
                    "List the open windows, each with its id, application and title, then \
                    the programs running, the largest in memory first. A window behind \
                    another is listed too.",
                    json!({}),
                ),
                SystemTool::Volume => (
                    "Give the sound's volume in percent and whether it is muted.",
                    json!({}),
                ),
                SystemTool::SetVolume => (
                    "Set the sound's volume, from 0 to 100 percent.",
                    json!({ "level": { "type": "integer", "minimum": 0, "maximum": 100 } }),
                ),
                SystemTool::OpenApp => (
                    "Open an application by its name, or bring it to the front when it is \
                    already open.",
                    json!({ "name": { "type": "string" } }),
                ),
                SystemTool::OpenFolder => (
                    "Open a folder in the file manager.",
                    json!({ "path": { "type": "string", "description": PATH } }),
                ),
                SystemTool::PlaceWindow => place_window_as_read(),
                SystemTool::MinimizeAll => (
                    "Minimize every open window except Jarvis's own.",
                    json!({}),
                ),
                SystemTool::CloseWindow => close_window_as_read(),
            };
            tool(each.name(), description, &properties)
        })
        .collect()
}
