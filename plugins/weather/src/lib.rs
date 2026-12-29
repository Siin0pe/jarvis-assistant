//! `jarvis.weather`, Jarvis's weather plugin (JAR-542, ADR-0184): an MCP
//! server with no tool, which reads the weather of the user's city from
//! Open-Meteo and pushes it to the core, repeated each minute.

#![forbid(unsafe_code)]

mod client;
mod forecast;
#[cfg(test)]
mod test_server;
mod watch;
mod words;

use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub use client::{Config, ReadError};
use jarvis_protocol::{
    NoticeLevel, PLUGIN_NOTICE_CLEAR_METHOD, PLUGIN_NOTICE_METHOD, PLUGIN_WEATHER_METHOD,
    PluginNotice, PluginNoticeClear, PluginWeather, Timestamp,
};
use rmcp::model::{
    CustomNotification, ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig,
    ServerNotification,
};
use rmcp::service::{NotificationContext, RequestContext};
use rmcp::{ErrorData, Peer, RoleServer, ServerHandler};
use tokio::sync::Mutex;
use tokio_util::sync::{CancellationToken, DropGuard};

use client::OpenMeteo;
use watch::{Turn, Watch};

/// The pause between two turns: the core keeps a reading a full queue
/// dropped until the next one (ADR-0151, point 4).
const TURN: Duration = Duration::from_secs(60);

/// The weather plugin's MCP server.
#[derive(Debug, Clone)]
pub struct WeatherServer {
    /// Taken by the one task that reads.
    watch: Arc<Mutex<Option<Watch>>>,
    /// Ends the task when the last copy of the server goes.
    stop: CancellationToken,
    _guard: Arc<DropGuard>,
}

impl WeatherServer {
    /// A server for `city`. Nothing is asked before the client is there.
    ///
    /// # Errors
    ///
    /// [`ReadError::Request`] when the HTTP client cannot be built.
    pub fn new(city: &str, config: Config) -> Result<Self, ReadError> {
        let watch = Watch::new(OpenMeteo::new(config)?, city);
        let stop = CancellationToken::new();
        Ok(Self {
            watch: Arc::new(Mutex::new(Some(watch))),
            _guard: Arc::new(stop.clone().drop_guard()),
            stop,
        })
    }
}

impl ServerHandler for WeatherServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
    }

    fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> impl Future<Output = Result<ListToolsResult, ErrorData>> + Send + '_ {
        std::future::ready(Ok(ListToolsResult::with_all_items(Vec::new())))
    }

    async fn on_initialized(&self, context: NotificationContext<RoleServer>) {
        let Some(watch) = self.watch.lock().await.take() else {
            return;
        };
        let stop = self.stop.clone();
        tokio::spawn(async move {
            tokio::select! {
                () = stop.cancelled() => {}
                () = run(watch, context.peer) => {}
            }
        });
    }
}

/// Takes a turn each [`TURN`] until the client is gone.
async fn run(mut watch: Watch, peer: Peer<RoleServer>) {
    // An earlier run may have said that its city names no place.
    let mut clear = notification(
        PLUGIN_NOTICE_CLEAR_METHOD,
        &PluginNoticeClear {
            tag: UNKNOWN_CITY.to_owned(),
        },
    );
    loop {
        let (cleared, pushed) = match watch.turn(now()).await {
            Turn::Nothing => (None, None),
            Turn::Reading(reading) => (
                clear.take(),
                notification(PLUGIN_WEATHER_METHOD, &PluginWeather { reading }),
            ),
            Turn::UnknownCity => (None, notification(PLUGIN_NOTICE_METHOD, &unknown_city())),
        };
        for notification in cleared.into_iter().chain(pushed) {
            let sent = peer
                .send_notification(ServerNotification::CustomNotification(notification))
                .await;
            if sent.is_err() {
                return;
            }
        }
        tokio::time::sleep(TURN).await;
    }
}

/// The tag of the notice of a city no place has.
const UNKNOWN_CITY: &str = "unknown-city";

/// The notice of a city no place has.
fn unknown_city() -> PluginNotice {
    PluginNotice {
        level: NoticeLevel::Error,
        text: words::unknown_city(),
        spoken: true,
        actions: Vec::new(),
        tag: Some(UNKNOWN_CITY.to_owned()),
    }
}

fn notification(method: &str, params: &impl serde::Serialize) -> Option<CustomNotification> {
    // These types always serialize.
    let params = serde_json::to_value(params).ok()?;
    Some(CustomNotification::new(method, Some(params)))
}

/// The wall clock; its epoch for a clock set before it.
fn now() -> Timestamp {
    let since = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    Timestamp::new(u64::try_from(since.as_millis()).unwrap_or(u64::MAX))
}

#[cfg(test)]
mod tests;
