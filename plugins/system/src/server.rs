//! The MCP side: the tools, their arguments from the model, their results.

use jarvis_protocol_derive::WireName;
use rmcp::ServerHandler;
use rmcp::handler::server::tool::parse_json_object;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ErrorData,
    ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool,
};
use rmcp::service::{RequestContext, RoleServer};
use serde::Deserialize;
use serde_json::{Map, Number, Value, json};
use tokio_util::sync::CancellationToken;

use crate::calculate::calculate;
use crate::clock::time;
use crate::duration::{Asked, duration, when};
use crate::error::SystemError;
use crate::launch::{open_app, open_folder};
use crate::readings::{disks, machine, programs};
use crate::volume::{read_volume, set_volume};

/// The system plugin's server.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemServer;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NoArgs {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TimeArgs {
    time_zone: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExpressionArgs {
    expression: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DurationArgs {
    start: String,
    end: String,
    #[serde(default, rename = "pauseMinutes")]
    pause_minutes: u32,
    #[serde(default)]
    times: u32,
    #[serde(rename = "perHour")]
    per_hour: Option<Number>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WhenArgs {
    asked: Asked,
    known: String,
    lasts: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LevelArgs {
    level: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NameArgs {
    name: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PathArgs {
    path: String,
}

/// The tools of this plugin. Each name is written once, here: the list
/// served, the dispatch and the tests read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, WireName)]
#[wire_name(get = "name", from = "from_name", all = "ALL")]
enum SystemTool {
    #[serde(rename = "system.time")]
    Time,
    #[serde(rename = "system.calculate")]
    Calculate,
    #[serde(rename = "system.duration")]
    Duration,
    #[serde(rename = "system.when")]
    When,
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
}

/// The arguments a call may leave out.
const OPTIONAL: &[&str] = &["timeZone", "pauseMinutes", "times", "perHour"];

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

/// A time in ISO 8601, `06:30`.
const TIME: &str = "^([01][0-9]|2[0-3]):[0-5][0-9]$";

/// What the folder argument accepts, as the model reads it.
const PATH: &str = "An absolute path, or a usual folder by its name: \"bureau\" (desktop), \
\"documents\", \"téléchargements\" (downloads), \"images\", \"musique\", \"vidéos\", \
\"dossier personnel\" (home), in French or in English, alone or followed by the rest of the \
path. Never guess the user's folder.";

/// What `system.duration` does and what it takes, as the model reads it.
fn duration_as_read() -> (&'static str, Value) {
    (
        "Give the time between two times of day, nights included, once and for \
         several days, and what they pay. Call it whenever a request gives a start and an \
         end. \
         Example: \"2 nuits de 20h45 à 5h ?\" → \
         {\"start\":\"20:45\",\"end\":\"05:00\",\"times\":2}; \
         \"je gagne combien, 3 jours de 9h à 17h à 20 € de l'heure ?\" → \
         {\"start\":\"09:00\",\"end\":\"17:00\",\"times\":3,\"perHour\":20}.",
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
        "Give the time something begins, or the time it ends, from the other one and how long \
         it lasts, past midnight too. When the user gives both times, call \
         system.duration instead. \
         Example: \"ça commence à 16h45 et dure 3h10, ça finit quand ?\" → \
         {\"asked\":\"end\",\"known\":\"16:45\",\"lasts\":\"03:10\"}; \
         \"debout à 7h, je veux 9 heures de sommeil, au lit quand ?\" → \
         {\"asked\":\"start\",\"known\":\"07:00\",\"lasts\":\"09:00\"}.",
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

fn tools() -> Vec<Tool> {
    SystemTool::ALL
        .into_iter()
        .map(|each| {
            let (description, properties) = match each {
                SystemTool::Time => (
                    "Give the date, time and weekday, here or in another city or country. \
                     Never work out a time difference yourself. \
                     Example: \"quel jour sommes-nous ?\" → {}; \
                     \"quelle heure est-il à Tokyo ?\" → {\"timeZone\":\"Asia/Tokyo\"}.",
                    json!({ "timeZone": {
                        "type": "string",
                        "description": "Only for another place: its IANA time zone.",
                    } }),
                ),
                SystemTool::Calculate => (
                    "Work out a calculation exactly: arithmetic, a percentage, a conversion of \
                     units, cups and spoons included. Call it for every calculation, even an \
                     easy one, and never count yourself. It knows no currency rate; from one time of day to another, call \
                     system.duration. \
                     Example: \"combien font 17,5 % de 2 349,90 ?\" → \
                     {\"expression\":\"17.5% of 2349.90\"}; \
                     \"80 kilos en livres ?\" → {\"expression\":\"80 kg to pounds\"}; \
                     \"combien de Go dans 3 To ?\" → {\"expression\":\"3 TB to GB\"}.",
                    json!({ "expression": {
                        "type": "string",
                        "description": "Numbers with a point and no space, units in English: \
                                        \"1250 / 7\", \"2349 * 1.2\" to add 20%, \
                                        \"3 feet 5 inches to cm\", \
                                        \"437 km / (5 hours) to km/h\", \"20 °C to °F\", \
                                        \"sin(30°)\", \"half a day\" as \"1/2 day\", \
                                        \"16:45 + 3 h 10 min\" a duration later.",
                    } }),
                ),
                SystemTool::Duration => duration_as_read(),
                SystemTool::When => when_as_read(),
                SystemTool::Disks => (
                    "Give each disk's free and total space. \
                     Example: \"combien de place reste-t-il sur mon disque ?\" → {}.",
                    json!({}),
                ),
                SystemTool::Machine => (
                    "Give the system, the processor, the memory used and free, and the battery. \
                     Example: \"il me reste combien de batterie ?\" → {}.",
                    json!({}),
                ),
                SystemTool::Programs => (
                    "List the open windows, each with its application and title, then the \
                     programs running, the largest in memory first. Call it to know whether an \
                     application is open: looking at the screen misses a window behind another. \
                     Example: \"quels programmes sont ouverts ?\" → {}; \
                     \"tu vois ma calculatrice ouverte ?\" → {}.",
                    json!({}),
                ),
                SystemTool::Volume => (
                    "Give the sound's volume in percent and whether it is muted. \
                     Example: \"le son est à combien ?\" → {}.",
                    json!({}),
                ),
                SystemTool::SetVolume => (
                    "Set the sound's volume, from 0 to 100 percent. \
                     Example: \"mets le son à 30\" → {\"level\":30}.",
                    json!({ "level": { "type": "integer", "minimum": 0, "maximum": 100 } }),
                ),
                SystemTool::OpenApp => (
                    "Open an application by its name, or bring it to the front when it is \
                     already open. \
                     Example: \"ouvre la calculatrice\" → {\"name\":\"calculatrice\"}; \
                     \"lance Word\" → {\"name\":\"Word\"}.",
                    json!({ "name": { "type": "string" } }),
                ),
                SystemTool::OpenFolder => (
                    "Open a folder in the file manager. \
                     Example: \"ouvre mes téléchargements\" → {\"path\":\"téléchargements\"}.",
                    json!({ "path": { "type": "string", "description": PATH } }),
                ),
            };
            tool(each.name(), description, &properties)
        })
        .collect()
}

/// Parses the arguments of `name` and does it. Blocking.
fn run(
    name: &str,
    arguments: Map<String, Value>,
    cancel: &CancellationToken,
) -> Result<Result<String, SystemError>, ErrorData> {
    // Nothing is started for a call nobody waits for any more.
    if cancel.is_cancelled() {
        return Err(ErrorData::internal_error("cancelled", None));
    }
    let Some(tool) = SystemTool::from_name(name) else {
        return Err(ErrorData::invalid_params(
            format!("unknown tool {name}"),
            None,
        ));
    };
    Ok(match tool {
        SystemTool::Time => time(
            parse_json_object::<TimeArgs>(arguments)?
                .time_zone
                .as_deref(),
        ),
        SystemTool::Calculate => {
            calculate(&parse_json_object::<ExpressionArgs>(arguments)?.expression)
        }
        SystemTool::Duration => {
            let args = parse_json_object::<DurationArgs>(arguments)?;
            duration(
                &args.start,
                &args.end,
                args.pause_minutes,
                args.times,
                args.per_hour.as_ref(),
            )
        }
        SystemTool::When => {
            let args = parse_json_object::<WhenArgs>(arguments)?;
            when(args.asked, &args.known, &args.lasts)
        }
        SystemTool::Disks => parse_json_object::<NoArgs>(arguments).map(|_none| disks())?,
        SystemTool::Machine => parse_json_object::<NoArgs>(arguments).map(|_none| machine())?,
        SystemTool::Programs => parse_json_object::<NoArgs>(arguments).map(|_none| programs())?,
        SystemTool::Volume => parse_json_object::<NoArgs>(arguments).map(|_none| read_volume())?,
        SystemTool::SetVolume => set_volume(parse_json_object::<LevelArgs>(arguments)?.level),
        SystemTool::OpenApp => open_app(&parse_json_object::<NameArgs>(arguments)?.name),
        SystemTool::OpenFolder => open_folder(&parse_json_object::<PathArgs>(arguments)?.path),
    })
}

impl ServerHandler for SystemServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
    }

    fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> impl Future<Output = Result<ListToolsResult, ErrorData>> + Send + '_ {
        std::future::ready(Ok(ListToolsResult::with_all_items(tools())))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let arguments = request.arguments.unwrap_or_default();
        let name = request.name;
        let cancel = context.ct.clone();
        let done = tokio::task::spawn_blocking(move || run(&name, arguments, &cancel))
            .await
            .map_err(|error| ErrorData::internal_error(error.to_string(), None))??;
        Ok(match done {
            Ok(text) => CallToolResult::success(vec![ContentBlock::text(text)]).into(),
            Err(error) => CallToolResult::error(vec![ContentBlock::text(error.to_string())]).into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small model copies an example better than it follows a rule.
    #[test]
    fn every_tool_shows_an_example() {
        let served: Vec<String> = tools().iter().map(|tool| tool.name.to_string()).collect();
        let named: Vec<&str> = SystemTool::ALL.iter().map(SystemTool::name).collect();
        assert_eq!(served, named);
        for tool in tools() {
            let description = tool.description.as_deref().unwrap_or_default();
            assert!(description.contains("Example: \""), "{}", tool.name);
        }
    }

    /// The tools the manifest declares are the tools served, in order.
    #[test]
    fn the_manifest_declares_the_tools_served() {
        let manifest =
            jarvis_protocol::PluginManifest::from_toml(include_str!("../jarvis-plugin.toml"))
                .expect("a valid manifest");
        let declared: Vec<String> = manifest
            .engine
            .expect("an engine surface")
            .tools
            .into_iter()
            .map(|tool| tool.name)
            .collect();
        let served: Vec<&str> = SystemTool::ALL.iter().map(SystemTool::name).collect();
        assert_eq!(declared, served);
    }

    #[test]
    fn an_unknown_argument_or_a_text_volume_is_refused() {
        let refused = |name: &str, arguments: Value| {
            let Value::Object(arguments) = arguments else {
                panic!("an object");
            };
            run(name, arguments, &CancellationToken::new()).is_err()
        };
        assert!(refused("system.time", json!({ "command": "format c:" })));
        assert!(refused("system.set_volume", json!({ "level": "fort" })));
        assert!(refused("system.run", json!({})));
    }
}
