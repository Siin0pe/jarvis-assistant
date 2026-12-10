//! The plugins' notices (`notifications/jarvis/notice`), shown in the HUD:
//! only from a plugin with the `notify` right, a later one with the same tag
//! replacing the earlier, `notice_clear` closing it, and said aloud only
//! when the answers are (quiet hours are not built yet).

use std::collections::HashSet;
use std::sync::Arc;

use jarvis_protocol::{Event, Notice, NoticeId, PluginId, PluginNotice, PluginNoticeMessage};
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::events::EventBus;

/// Whether the answers are said aloud (`voice.output`, EF-14), read at
/// each spoken notice: the orchestrator's setting, given by the application.
pub type VoiceOutput = Arc<dyn Fn() -> bool + Send + Sync>;

/// A notice's longest text, in characters (`PluginNotice::text`).
const TEXT_CHARS: usize = 300;

/// A notice's most buttons (`PluginNotice::actions`).
const ACTIONS: usize = 3;

/// Publishes the plugins' notices on the bus.
pub(crate) struct NoticeRelay {
    bus: EventBus,
    /// The plugins with the `notify` right.
    allowed: HashSet<PluginId>,
    voice_output: VoiceOutput,
}

impl NoticeRelay {
    /// A relay to `bus` for the plugins in `allowed`.
    pub(crate) fn new(
        bus: EventBus,
        allowed: HashSet<PluginId>,
        voice_output: VoiceOutput,
    ) -> Self {
        Self {
            bus,
            allowed,
            voice_output,
        }
    }

    /// Publishes every notice `received` brings, until nobody can send one.
    pub(crate) async fn run(self, mut received: mpsc::Receiver<(PluginId, PluginNoticeMessage)>) {
        while let Some((plugin_id, message)) = received.recv().await {
            self.apply(plugin_id, message);
        }
    }

    /// Shows, replaces or closes one notice. One the plugin may not send is
    /// dropped and logged, without its text: it may hold user content.
    pub(crate) fn apply(&self, plugin_id: PluginId, message: PluginNoticeMessage) {
        if !self.allowed.contains(&plugin_id) {
            tracing::warn!(plugin_id = %plugin_id, "notice of a plugin without the notify right dropped");
            return;
        }
        match message {
            PluginNoticeMessage::Show(notice) => self.show(plugin_id, notice),
            PluginNoticeMessage::Clear(clear) => self.bus.dismiss(tagged(&plugin_id, &clear.tag)),
        }
    }

    fn show(&self, plugin_id: PluginId, notice: PluginNotice) {
        if notice.text.chars().count() > TEXT_CHARS || notice.actions.len() > ACTIONS {
            tracing::warn!(plugin_id = %plugin_id, actions = notice.actions.len(), "plugin notice too long, dropped");
            return;
        }
        // A tagged notice's id comes from its tag: the next one closes it
        // by id, and nothing is kept per tag (a plugin may send new ones
        // without end; the bus keeps the open notices, bounded).
        let id = match &notice.tag {
            Some(tag) => {
                let id = tagged(&plugin_id, tag);
                self.bus.dismiss(id.clone());
                id
            }
            None => NoticeId::new(Uuid::now_v7().to_string()),
        };
        let notice = Notice {
            id,
            plugin_id: Some(plugin_id),
            level: notice.level,
            text: notice.text,
            spoken: notice.spoken && (self.voice_output)(),
            actions: notice.actions,
        };
        self.bus.publish(None, Event::Notice { notice });
    }
}

/// The id of `plugin_id`'s notice tagged `tag`.
fn tagged(plugin_id: &PluginId, tag: &str) -> NoticeId {
    NoticeId::new(format!("{plugin_id}/{tag}"))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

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
        relay_with_voice(bus, true)
    }

    fn relay_with_voice(bus: &EventBus, voice_output: bool) -> NoticeRelay {
        NoticeRelay::new(
            bus.clone(),
            HashSet::from([PluginId::new("jarvis.mail")]),
            Arc::new(move || voice_output),
        )
    }

    fn spoken(text: &str) -> PluginNoticeMessage {
        let PluginNoticeMessage::Show(notice) = notice(text, None) else {
            unreachable!("notice builds a notice")
        };
        PluginNoticeMessage::Show(PluginNotice {
            spoken: true,
            ..notice
        })
    }

    #[test]
    fn says_a_notice_aloud_only_when_the_answers_are() {
        for voice_output in [true, false] {
            let bus = EventBus::new();
            let mut events = bus.subscribe();
            relay_with_voice(&bus, voice_output).apply(PluginId::new("jarvis.mail"), spoken("x"));
            let Event::Notice { notice } = next(&mut events) else {
                panic!("no notice");
            };
            assert_eq!(notice.spoken, voice_output);
        }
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
        let relay = relay(&bus);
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
        let relay = relay(&bus);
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

    #[test]
    fn three_buttons_fit_and_two_untagged_notices_both_show() {
        let bus = EventBus::new();
        let mut events = bus.subscribe();
        let relay = relay(&bus);
        let button = NoticeAction {
            label: "Ok".to_owned(),
            tool: "mail.read".to_owned(),
            arguments: json!({}),
        };
        let furnished = PluginNoticeMessage::Show(PluginNotice {
            level: NoticeLevel::Info,
            text: "x".to_owned(),
            spoken: false,
            actions: vec![button; ACTIONS],
            tag: None,
        });
        relay.apply(PluginId::new("jarvis.mail"), furnished);
        let Event::Notice { notice: first } = next(&mut events) else {
            panic!("no notice");
        };
        relay.apply(PluginId::new("jarvis.mail"), notice("second", None));
        let Event::Notice { notice: second } = next(&mut events) else {
            panic!("no second notice");
        };
        // Untagged: neither replaces the other.
        assert_ne!(first.id, second.id);
        assert_eq!(events.try_recv().unwrap_err(), TryRecvError::Empty);
    }

    #[tokio::test]
    async fn the_relay_ends_when_no_plugin_can_send_any_more() {
        let bus = EventBus::new();
        let (send, received) = mpsc::channel(1);
        let task = tokio::spawn(relay(&bus).run(received));
        drop(send);
        task.await.unwrap();
    }
}
