//! The client side of a plugin's MCP session: forwards the plugin's notices
//! (`notifications/jarvis/notice`, `notice_clear`) and what it has next
//! (`upcoming`) or reads of the weather (`weather`) to the core.

use jarvis_protocol::{
    NoticeLevel, NoticeSender, PLUGIN_NOTICE_CLEAR_METHOD, PLUGIN_NOTICE_METHOD,
    PLUGIN_UPCOMING_METHOD, PLUGIN_WEATHER_METHOD, PluginId, PluginNotice, PluginNoticeClear,
    PluginNoticeMessage, PluginUpcoming, PluginWeather,
};
use rmcp::ClientHandler;
use rmcp::model::CustomNotification;
use rmcp::service::{NotificationContext, RoleClient};
use tokio::sync::mpsc::error::TrySendError;

/// Hands each notice of one plugin to the core, never waiting: a notice past
/// the queue's capacity is dropped and logged (ADR-0029).
pub(crate) struct Notices {
    plugin_id: PluginId,
    sender: NoticeSender,
}

impl Notices {
    /// Forwards `plugin_id`'s notices to `sender`.
    pub(crate) fn new(plugin_id: PluginId, sender: NoticeSender) -> Self {
        Self { plugin_id, sender }
    }

    /// Reads one custom notification and queues it. A notice the core
    /// cannot read is dropped and logged by its method only: its text may
    /// hold user content.
    fn forward(&self, notification: &CustomNotification) {
        let method = notification.method.as_str();
        let message = match method {
            PLUGIN_NOTICE_METHOD => notification
                .params_as::<PluginNotice>()
                .map(|notice| notice.map(PluginNoticeMessage::Show)),
            PLUGIN_NOTICE_CLEAR_METHOD => notification
                .params_as::<PluginNoticeClear>()
                .map(|clear| clear.map(PluginNoticeMessage::Clear)),
            PLUGIN_UPCOMING_METHOD => notification
                .params_as::<PluginUpcoming>()
                .map(|upcoming| upcoming.map(PluginNoticeMessage::Upcoming)),
            PLUGIN_WEATHER_METHOD => notification
                .params_as::<PluginWeather>()
                .map(|weather| weather.map(PluginNoticeMessage::Weather)),
            _ => {
                tracing::debug!(plugin_id = %self.plugin_id, method, "unknown plugin notification ignored");
                return;
            }
        };
        let message = match message {
            Ok(Some(message)) => message,
            Ok(None) => {
                tracing::warn!(plugin_id = %self.plugin_id, method, "plugin notice without params dropped");
                return;
            }
            Err(err) => {
                // serde_json's message may quote a value: only its kind and
                // position are logged.
                tracing::warn!(plugin_id = %self.plugin_id, method, category = ?err.classify(), line = err.line(), column = err.column(), "unreadable plugin notice dropped");
                return;
            }
        };
        if matches!(
            &message,
            PluginNoticeMessage::Show(notice) if notice.level == NoticeLevel::Error
        ) {
            // Neither the notice's text nor its tag is logged: either may hold
            // user content (docs/rules/security.md, « Never log secrets, tokens, or file and mail contents »).
            tracing::warn!(plugin_id = %self.plugin_id, "plugin reported an error notice");
        }
        // A copy: each message owns its id.
        match self.sender.try_send((self.plugin_id.clone(), message)) {
            Ok(()) => {}
            Err(TrySendError::Full(_dropped)) => {
                tracing::warn!(plugin_id = %self.plugin_id, method, "plugin notice queue full, notice dropped");
            }
            Err(TrySendError::Closed(_dropped)) => {
                tracing::debug!(plugin_id = %self.plugin_id, method, "nobody reads plugin notices, notice dropped");
            }
        }
    }
}

impl ClientHandler for Notices {
    async fn on_custom_notification(
        &self,
        notification: CustomNotification,
        _context: NotificationContext<RoleClient>,
    ) {
        self.forward(&notification);
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;
    use std::sync::{Arc, LazyLock};

    use parking_lot::Mutex;
    use serde_json::json;
    use tokio::sync::mpsc;
    use tokio::sync::mpsc::error::TryRecvError;
    use tracing::field::{Field, Visit};
    use tracing::subscriber::NoSubscriber;
    use tracing::{Dispatch, Event, Level, Metadata, Subscriber, span};

    use super::{
        CustomNotification, NoticeLevel, Notices, PLUGIN_NOTICE_CLEAR_METHOD, PLUGIN_NOTICE_METHOD,
        PLUGIN_UPCOMING_METHOD, PLUGIN_WEATHER_METHOD, PluginId, PluginNoticeMessage,
    };
    use jarvis_protocol::Lang;

    /// Keeps a second subscriber alive so another test's thread cannot cache
    /// a callsite as unwanted (tracing-core 0.1.36).
    static SECOND_DISPATCH: LazyLock<Dispatch> =
        LazyLock::new(|| Dispatch::new(NoSubscriber::new()));

    #[derive(Clone, Default)]
    struct RecordedLogs(Arc<Mutex<Vec<(Level, String)>>>);

    struct Fields(String);

    impl Visit for Fields {
        fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
            write!(self.0, "{}={value:?} ", field.name()).unwrap();
        }
    }

    impl Subscriber for RecordedLogs {
        fn enabled(&self, _metadata: &Metadata<'_>) -> bool {
            true
        }

        fn new_span(&self, _span: &span::Attributes<'_>) -> span::Id {
            span::Id::from_u64(1)
        }

        fn record(&self, _span: &span::Id, _values: &span::Record<'_>) {}

        fn record_follows_from(&self, _span: &span::Id, _follows: &span::Id) {}

        fn event(&self, event: &Event<'_>) {
            let mut fields = Fields(String::new());
            event.record(&mut fields);
            self.0.lock().push((*event.metadata().level(), fields.0));
        }

        fn enter(&self, _span: &span::Id) {}

        fn exit(&self, _span: &span::Id) {}
    }

    fn notice(text: &str) -> CustomNotification {
        CustomNotification::new(
            PLUGIN_NOTICE_METHOD,
            Some(json!({ "level": "info", "text": { "en": text, "fr": text }, "tag": null })),
        )
    }

    #[test]
    fn forwards_a_notice_and_a_clear() {
        let (sender, mut received) = mpsc::channel(4);
        let notices = Notices::new(PluginId::new("jarvis.echo"), sender);
        notices.forward(&notice("Nouveau mail"));
        notices.forward(&CustomNotification::new(
            PLUGIN_NOTICE_CLEAR_METHOD,
            Some(json!({ "tag": "mail" })),
        ));
        let (plugin, first) = received.try_recv().unwrap();
        assert_eq!(plugin.as_str(), "jarvis.echo");
        assert!(
            matches!(&first, PluginNoticeMessage::Show(shown) if shown.text.get(Lang::Fr) == "Nouveau mail" && shown.level == NoticeLevel::Info),
            "{first:?}"
        );
        let (_, second) = received.try_recv().unwrap();
        assert!(
            matches!(&second, PluginNoticeMessage::Clear(clear) if clear.tag == "mail"),
            "{second:?}"
        );
    }

    #[test]
    fn forwards_what_comes_next_and_drops_an_unknown_field() {
        let (sender, mut received) = mpsc::channel(4);
        let notices = Notices::new(PluginId::new("jarvis.echo"), sender);
        for params in [
            json!({ "next": null, "extra": 1 }),
            json!({ "next": { "atMs": 5, "title": "x" } }),
        ] {
            notices.forward(&CustomNotification::new(
                PLUGIN_UPCOMING_METHOD,
                Some(params),
            ));
        }
        let (_, kept) = received.try_recv().unwrap();
        assert!(
            matches!(&kept, PluginNoticeMessage::Upcoming(pushed) if pushed.next.as_ref().is_some_and(|next| next.title == "x")),
            "{kept:?}"
        );
        assert_eq!(received.try_recv().unwrap_err(), TryRecvError::Empty);
    }

    #[test]
    fn forwards_a_reading_of_the_weather() {
        let (sender, mut received) = mpsc::channel(4);
        let notices = Notices::new(PluginId::new("jarvis.echo"), sender);
        notices.forward(&CustomNotification::new(
            PLUGIN_WEATHER_METHOD,
            Some(json!({ "reading": {
                "place": "Lyon", "temperatureC": 4, "sky": "rain", "readAtMs": 5
            } })),
        ));
        let (_, kept) = received.try_recv().unwrap();
        assert!(
            matches!(&kept, PluginNoticeMessage::Weather(pushed) if pushed.reading.place == "Lyon"),
            "{kept:?}"
        );
    }

    #[test]
    fn drops_what_it_cannot_read_and_what_does_not_fit() {
        let (sender, mut received) = mpsc::channel(1);
        let notices = Notices::new(PluginId::new("jarvis.echo"), sender);
        // Unknown field, missing params, unknown method: nothing queued.
        notices.forward(&CustomNotification::new(
            PLUGIN_NOTICE_METHOD,
            Some(json!({ "level": "info", "text": { "en": "x", "fr": "x" }, "tag": null, "extra": 1 })),
        ));
        notices.forward(&CustomNotification::new(PLUGIN_NOTICE_METHOD, None));
        notices.forward(&CustomNotification::new("notifications/other", None));
        assert_eq!(received.try_recv().unwrap_err(), TryRecvError::Empty);
        // The queue holds one: the second is dropped, never waited for.
        notices.forward(&notice("un"));
        notices.forward(&notice("deux"));
        let (_, kept) = received.try_recv().unwrap();
        assert!(
            matches!(&kept, PluginNoticeMessage::Show(shown) if shown.text.get(Lang::Fr) == "un")
        );
        assert_eq!(received.try_recv().unwrap_err(), TryRecvError::Empty);
    }

    #[test]
    fn an_error_notice_is_logged_without_its_text_or_tag() {
        let logs = RecordedLogs::default();
        let _guard = tracing::subscriber::set_default(logs.clone());
        LazyLock::force(&SECOND_DISPATCH);

        let (sender, mut received) = mpsc::channel(4);
        let notices = Notices::new(PluginId::new("jarvis.reminders"), sender);
        notices.forward(&notice("secret info"));
        notices.forward(&CustomNotification::new(
            PLUGIN_NOTICE_METHOD,
            Some(json!({
                "level": "error",
                "text": { "en": "secret reminder text", "fr": "texte secret du rappel" },
                "spoken": true,
                "tag": "secret-tag"
            })),
        ));

        let _info = received.try_recv().unwrap();
        let (_, error) = received.try_recv().unwrap();
        assert!(
            matches!(&error, PluginNoticeMessage::Show(shown) if shown.level == NoticeLevel::Error),
            "{error:?}"
        );

        let warnings: Vec<String> = logs
            .0
            .lock()
            .iter()
            .filter(|(level, _)| *level == Level::WARN)
            .map(|(_, line)| line.clone())
            .collect();
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].contains("jarvis.reminders"), "{}", warnings[0]);
        assert!(!warnings[0].contains("secret"), "{}", warnings[0]);
        assert!(!warnings[0].contains("texte"), "{}", warnings[0]);
    }
}
