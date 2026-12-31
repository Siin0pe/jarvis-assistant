use jarvis_protocol::{Lang, PluginManifest, PluginPermission, SettingKind};
use rmcp::service::RoleClient;
use rmcp::{ClientHandler, ServiceExt as _};
use tokio::sync::mpsc;

use super::{
    Config, CustomNotification, Duration, HomeOpen, NotificationContext, PLUGIN_HOME_LINE_METHOD,
    PLUGIN_NOTICE_CLEAR_METHOD, PLUGIN_NOTICE_METHOD, PluginHomeLine, PluginNotice,
    PluginNoticeClear, SEVERAL_CITIES, UNKNOWN_CITY, WeatherServer,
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

    // The client may handle the notices in any order.
    let mut clears = Vec::new();
    let mut weather = None;
    for _ in 0..3 {
        let notification = tokio::time::timeout(Duration::from_secs(10), received.recv())
            .await
            .unwrap()
            .unwrap();
        if notification.method == PLUGIN_HOME_LINE_METHOD {
            weather = Some(notification);
        } else {
            clears.push(notification);
        }
    }
    // The notices of an earlier, unknown or shared city go once a place is read.
    let mut tags = Vec::new();
    for clear in clears {
        assert_eq!(clear.method, PLUGIN_NOTICE_CLEAR_METHOD);
        let cleared: PluginNoticeClear = serde_json::from_value(clear.params.unwrap()).unwrap();
        tags.push(cleared.tag);
    }
    assert!(tags.iter().any(|tag| tag == UNKNOWN_CITY), "{tags:?}");
    assert!(tags.iter().any(|tag| tag == SEVERAL_CITIES), "{tags:?}");
    let notification = weather.expect("a line");
    let pushed: PluginHomeLine = serde_json::from_value(notification.params.unwrap()).unwrap();
    let line = pushed.line.expect("a line");
    assert_eq!(line.open, Some(HomeOpen::Credit));
    let text = line.text.get(Lang::Fr);
    assert!(text.contains("Lyon, France"), "{text}");
    assert!(text.contains("4 °C"), "{text}");
    assert!(text.contains("Couvert"), "{text}");
    assert!(line.until_ms.is_some());
    assert!(line.lead.is_some());
    client.cancel().await.unwrap();
    serving.await.unwrap();
}

#[tokio::test]
async fn a_city_shared_by_several_places_sends_their_names_once() {
    let open_meteo = Server::start().await;
    open_meteo.find_several();
    let server = WeatherServer::new("Saint-Denis", open_meteo.config()).unwrap();
    let (to_server, from_client) = tokio::io::duplex(4096);
    let (sender, mut received) = mpsc::channel(4);
    let serving = tokio::spawn(async move {
        let running = server.serve(from_client).await.unwrap();
        running.waiting().await.unwrap();
    });
    let client = Client(sender).serve(to_server).await.unwrap();
    // The other city notice is cleared too, in either order of handling.
    let mut notice = None;
    let mut cleared = None;
    for _ in 0..2 {
        let notification = tokio::time::timeout(Duration::from_secs(10), received.recv())
            .await
            .unwrap()
            .unwrap();
        let params = notification.params.unwrap();
        if notification.method == PLUGIN_NOTICE_METHOD {
            notice = Some(serde_json::from_value::<PluginNotice>(params).unwrap());
        } else {
            assert_eq!(notification.method, PLUGIN_NOTICE_CLEAR_METHOD);
            cleared = Some(serde_json::from_value::<PluginNoticeClear>(params).unwrap());
        }
    }
    assert_eq!(cleared.expect("a clear").tag, UNKNOWN_CITY);
    let notice = notice.expect("a notice");
    assert_eq!(notice.tag.as_deref(), Some(SEVERAL_CITIES));
    assert!(notice.spoken);
    let text = notice.text.get(Lang::En);
    assert!(text.contains("Saint-Denis, La Réunion, France"), "{text}");
    assert!(
        text.contains("Saint-Denis, Île-de-France, France"),
        "{text}"
    );
    assert_eq!(open_meteo.requests().len(), 1);
    client.cancel().await.unwrap();
    serving.await.unwrap();
}

#[tokio::test]
async fn an_unknown_city_clears_the_shared_city_notice() {
    let open_meteo = Server::start().await;
    open_meteo.find_no_place();
    let server = WeatherServer::new("Nulle-Part", open_meteo.config()).unwrap();
    let (to_server, from_client) = tokio::io::duplex(4096);
    let (sender, mut received) = mpsc::channel(4);
    let serving = tokio::spawn(async move {
        let running = server.serve(from_client).await.unwrap();
        running.waiting().await.unwrap();
    });
    let client = Client(sender).serve(to_server).await.unwrap();
    let mut tags = Vec::new();
    for _ in 0..2 {
        let notification = tokio::time::timeout(Duration::from_secs(10), received.recv())
            .await
            .unwrap()
            .unwrap();
        if notification.method == PLUGIN_NOTICE_CLEAR_METHOD {
            let params = notification.params.unwrap();
            let cleared: PluginNoticeClear = serde_json::from_value(params).unwrap();
            tags.push(cleared.tag);
        }
    }
    assert_eq!(tags, [SEVERAL_CITIES.to_owned()]);
    client.cancel().await.unwrap();
    serving.await.unwrap();
}

/// Not started without a city, off until turned on, and its network reaches
/// the two hosts it is built to ask.
#[test]
fn the_manifest_asks_nothing_before_the_user_chose() {
    let manifest = PluginManifest::from_toml(include_str!("../jarvis-plugin.toml")).unwrap();
    assert!(!manifest.plugin.default_enabled);
    let home = manifest.home.as_ref().expect("a home section");
    assert!(home.line);
    assert_eq!(
        home.credit.as_ref().map(|credit| credit.url.as_str()),
        Some("https://open-meteo.com/")
    );
    assert!(
        home.credit
            .as_ref()
            .is_some_and(|credit| credit.text.get(Lang::Fr).contains("Open-Meteo"))
    );
    assert_eq!(
        manifest.plugin.permissions,
        [PluginPermission::Network, PluginPermission::Notify]
    );
    let [city] = manifest.settings.as_slice() else {
        panic!("one setting")
    };
    assert_eq!((city.key.as_str(), city.required), ("city", true));
    assert_eq!(city.kind, SettingKind::Text);
    assert_eq!(city.default, None);
    let config = Config::default();
    assert!(config.https_only);
    let asked =
        [config.geocoding, config.forecast].map(|address| reqwest::Url::parse(&address).unwrap());
    let hosts: Vec<&str> = asked.iter().filter_map(reqwest::Url::host_str).collect();
    assert_eq!(hosts, manifest.plugin.hosts);
}
