//! The MCP side: the tools, their arguments from the model, their results.

mod specs;

use rmcp::ServerHandler;
use rmcp::handler::server::tool::parse_json_object;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ErrorData,
    ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig,
};
use rmcp::service::{RequestContext, RoleServer};
use serde::Deserialize;
use serde_json::{Map, Number, Value};
use tokio_util::sync::CancellationToken;

use self::specs::{SystemTool, tools};
use crate::calculate::calculate;
use crate::clock::time;
use crate::duration::{Asked, duration, when};
use crate::error::SystemError;
use crate::launch::{open_app, open_folder};
use crate::readings::{disks, machine, programs};
use crate::volume::{read_volume, set_volume};
use crate::window_actions::{WindowPlace, close_window, minimize_all, place_window};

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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlaceWindowArgs {
    id: String,
    place: WindowPlace,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WindowIdArgs {
    id: String,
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
        SystemTool::PlaceWindow => {
            let args = parse_json_object::<PlaceWindowArgs>(arguments)?;
            place_window(&args.id, args.place)
        }
        SystemTool::MinimizeAll => {
            parse_json_object::<NoArgs>(arguments).map(|_none| minimize_all())?
        }
        SystemTool::CloseWindow => close_window(&parse_json_object::<WindowIdArgs>(arguments)?.id),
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
    use serde_json::json;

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

    /// Asked to show itself larger, the model must not take another window for
    /// Jarvis's own.
    #[test]
    fn the_tools_on_one_window_say_it_is_never_jarvis_s_own() {
        for tool in tools() {
            if ["system.place_window", "system.close_window"].contains(&tool.name.as_ref()) {
                let description = tool.description.as_deref().unwrap_or_default();
                assert!(
                    description.contains("another application, never Jarvis's own"),
                    "{description}"
                );
            }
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
        assert!(refused(
            "system.place_window",
            json!({ "id": "w1", "place": "top_left" })
        ));
        assert!(refused(
            "system.place_window",
            json!({ "id": "w1", "place": "left", "extra": true })
        ));
        assert!(refused("system.minimize_all", json!({ "id": "w1" })));
        assert!(refused(
            "system.close_window",
            json!({ "id": "w1", "force": true })
        ));
    }
}
