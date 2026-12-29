use jarvis_protocol::{PluginManifest, PluginPermission};
use rmcp::service::RoleClient;
use rmcp::{ClientHandler, ServiceExt as _};
use tokio::sync::mpsc;

use super::{
    Config, CustomNotification, Duration, NotificationContext, PLUGIN_NOTICE_CLEAR_METHOD,
    PLUGIN_WEATHER_METHOD, PluginNoticeClear, PluginWeather, UNKNOWN_CITY, WeatherServer,
};
use crate::test_server::Server;

struct Client(mpsc::Sender<CustomNotification>);

impl ClientHandler for Client {
    async fn on_custom_notification(
        &self,
        notification: CustomNotification,
        _context: NotificationContext<RoleClient>,
    ) {
        self.0.try_send(notification).unwrap();
    }
}

#[tokio::test]
async fn pushes_the_reading_once_the_client_is_there() {
    let open_meteo = Server::start().await;
    let server = WeatherServer::new("Lyon", open_meteo.config()).unwrap();
    assert_eq!(open_meteo.requests(), Vec::<String>::new());
    let (to_server, from_client) = tokio::io::duplex(4096);
    let (sender, mut received) = mpsc::channel(4);
    let serving = tokio::spawn(async move {
        let running = server.serve(from_client).await.unwrap();
        running.waiting().await.unwrap();
    });
    let client = Client(sender).serve(to_server).await.unwrap();

    // The client may handle the two in either order.
    let mut sent = Vec::new();
    for _ in 0..2 {
        let notification = tokio::time::timeout(Duration::from_secs(10), received.recv())
            .await
            .unwrap()
            .unwrap();
        sent.push(notification);
    }
    sent.sort_by_key(|notification| notification.method == PLUGIN_WEATHER_METHOD);
    let [clear, notification] = <[CustomNotification; 2]>::try_from(sent).unwrap();
    // The notice of an earlier, unknown city goes once a place is read.
    assert_eq!(clear.method, PLUGIN_NOTICE_CLEAR_METHOD);
    let cleared: PluginNoticeClear = serde_json::from_value(clear.params.unwrap()).unwrap();
    assert_eq!(cleared.tag, UNKNOWN_CITY);
    assert_eq!(notification.method, PLUGIN_WEATHER_METHOD);
    let pushed: PluginWeather = serde_json::from_value(notification.params.unwrap()).unwrap();
    assert_eq!(pushed.reading.place, "Lyon, France");
    client.cancel().await.unwrap();
    serving.await.unwrap();
}

/// Not started without a city, off until turned on, and its network reaches
/// the two hosts it is built to ask.
#[test]
fn the_manifest_asks_nothing_before_the_user_chose() {
    let manifest = PluginManifest::from_toml(include_str!("../jarvis-plugin.toml")).unwrap();
    assert!(!manifest.plugin.default_enabled);
    assert_eq!(
        manifest.plugin.permissions,
        [PluginPermission::Network, PluginPermission::Notify]
    );
    let [city] = manifest.settings.as_slice() else {
        panic!("one setting")
    };
    assert_eq!((city.key.as_str(), city.required), ("city", true));
    assert_eq!(city.default, None);
    let config = Config::default();
    assert!(config.https_only);
    let asked =
        [config.geocoding, config.forecast].map(|address| reqwest::Url::parse(&address).unwrap());
    let hosts: Vec<&str> = asked.iter().filter_map(reqwest::Url::host_str).collect();
    assert_eq!(hosts, manifest.plugin.hosts);
}
