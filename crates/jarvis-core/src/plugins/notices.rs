//! The plugins' notices (`notifications/jarvis/notice`), shown in the HUD:
//! only from a plugin with the `notify` right, a later one with the same tag
//! replacing the earlier, `notice_clear` closing it.

use std::collections::{HashMap, HashSet};

use jarvis_protocol::{Event, Notice, NoticeId, PluginId, PluginNotice, PluginNoticeMessage};
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::events::EventBus;

/// A notice's longest text, in characters (`PluginNotice::text`).
const TEXT_CHARS: usize = 300;

/// A notice's most buttons (`PluginNotice::actions`).
const ACTIONS: usize = 3;

/// Publishes the plugins' notices on the bus.
pub(crate) struct NoticeRelay {
    bus: EventBus,
    /// The plugins with the `notify` right.
    allowed: HashSet<PluginId>,
    /// The open notice of each plugin's tag.
    tags: HashMap<(PluginId, String), NoticeId>,
}

impl NoticeRelay {
    /// A relay to `bus` for the plugins in `allowed`.
    pub(crate) fn new(bus: EventBus, allowed: HashSet<PluginId>) -> Self {
        Self {
            bus,
            allowed,
            tags: HashMap::new(),
        }
    }

    /// Publishes every notice `received` brings, until nobody can send one.
    pub(crate) async fn run(
        mut self,
        mut received: mpsc::Receiver<(PluginId, PluginNoticeMessage)>,
    ) {
        while let Some((plugin_id, message)) = received.recv().await {
            self.apply(plugin_id, message);
        }
    }

    /// Shows, replaces or closes one notice. One the plugin may not send is
    /// dropped and logged, without its text: it may hold user content.
    pub(crate) fn apply(&mut self, plugin_id: PluginId, message: PluginNoticeMessage) {
        if !self.allowed.contains(&plugin_id) {
            tracing::warn!(plugin_id = %plugin_id, "notice of a plugin without the notify right dropped");
            return;
        }
        match message {
            PluginNoticeMessage::Show(notice) => self.show(plugin_id, notice),
            PluginNoticeMessage::Clear(clear) => {
                if let Some(id) = self.tags.remove(&(plugin_id, clear.tag)) {
                    self.bus.dismiss(id);
                }
            }
        }
    }

    fn show(&mut self, plugin_id: PluginId, notice: PluginNotice) {
        if notice.text.chars().count() > TEXT_CHARS || notice.actions.len() > ACTIONS {
            tracing::warn!(plugin_id = %plugin_id, actions = notice.actions.len(), "plugin notice too long, dropped");
            return;
        }
        let id = NoticeId::new(Uuid::now_v7().to_string());
        if let Some(tag) = notice.tag
            && let Some(previous) = self.tags.insert((plugin_id.clone(), tag), id.clone())
        {
            self.bus.dismiss(previous);
        }
        let notice = Notice {
            id,
            plugin_id: Some(plugin_id),
            level: notice.level,
            text: notice.text,
            spoken: notice.spoken,
            actions: notice.actions,
        };
        self.bus.publish(None, Event::Notice { notice });
    }
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{NoticeAction, NoticeLevel, PluginNoticeClear};
    use serde_json::json;
    use tokio::sync::broadcast::error::TryRecvError;

    use super::*;

    fn notice(text: &str, tag: Option<&str>) -> PluginNoticeMessage {
        PluginNoticeMessage::Show(PluginNotice {
            level: NoticeLevel::Info,
            text: text.to_owned(),
            spoken: false,
            actions: Vec::new(),
            tag: tag.map(str::to_owned),
        })
    }

    fn relay(bus: &EventBus) -> NoticeRelay {
        NoticeRelay::new(bus.clone(), HashSet::from([PluginId::new("jarvis.mail")]))
    }

    fn next(
        events: &mut tokio::sync::broadcast::Receiver<jarvis_protocol::EventEnvelope>,
    ) -> Event {
        events.try_recv().unwrap().event
    }

    #[test]
    fn shows_a_notice_of_its_plugin() {
        let bus = EventBus::new();
        let mut events = bus.subscribe();
        relay(&bus).apply(PluginId::new("jarvis.mail"), notice("Nouveau mail", None));
        let Event::Notice { notice } = next(&mut events) else {
            panic!("no notice");
        };
        assert_eq!(
            notice.plugin_id.as_ref().map(PluginId::as_str),
            Some("jarvis.mail")
        );
        assert_eq!(notice.text, "Nouveau mail");
    }

    #[test]
    fn a_tag_replaces_then_clears_its_notice() {
        let bus = EventBus::new();
        let mut events = bus.subscribe();
        let mut relay = relay(&bus);
        let mail = PluginId::new("jarvis.mail");
        relay.apply(mail.clone(), notice("1 mail", Some("inbox")));
        let Event::Notice { notice: first } = next(&mut events) else {
            panic!("no notice");
        };
        relay.apply(mail.clone(), notice("2 mails", Some("inbox")));
        assert_eq!(next(&mut events), Event::NoticeClosed { id: first.id });
        let Event::Notice { notice: second } = next(&mut events) else {
            panic!("no second notice");
        };
        relay.apply(
            mail,
            PluginNoticeMessage::Clear(PluginNoticeClear {
                tag: "inbox".to_owned(),
            }),
        );
        assert_eq!(next(&mut events), Event::NoticeClosed { id: second.id });
    }

    #[test]
    fn drops_what_a_plugin_may_not_send() {
        let bus = EventBus::new();
        let mut events = bus.subscribe();
        let mut relay = relay(&bus);
        // No `notify` right.
        relay.apply(PluginId::new("jarvis.files"), notice("x", None));
        // Too long, too many buttons.
        relay.apply(PluginId::new("jarvis.mail"), notice(&"a".repeat(301), None));
        let button = NoticeAction {
            label: "Ok".to_owned(),
            tool: "mail.read".to_owned(),
            arguments: json!({}),
        };
        let crowded = PluginNoticeMessage::Show(PluginNotice {
            level: NoticeLevel::Info,
            text: "x".to_owned(),
            spoken: false,
            actions: vec![button; 4],
            tag: None,
        });
        relay.apply(PluginId::new("jarvis.mail"), crowded);
        // A clear of an unknown tag changes nothing.
        relay.apply(
            PluginId::new("jarvis.mail"),
            PluginNoticeMessage::Clear(PluginNoticeClear {
                tag: "none".to_owned(),
            }),
        );
        assert_eq!(events.try_recv().unwrap_err(), TryRecvError::Empty);
        // 300 characters fit.
        relay.apply(PluginId::new("jarvis.mail"), notice(&"é".repeat(300), None));
        assert!(matches!(next(&mut events), Event::Notice { .. }));
    }
}
