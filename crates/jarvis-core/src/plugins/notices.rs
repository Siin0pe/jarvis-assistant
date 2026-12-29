//! The plugins' notices (`notifications/jarvis/notice`), shown in the HUD:
//! only from a plugin with the `notify` right, a later one with the same tag
//! replacing the earlier, `notice_clear` closing it, and said aloud only
//! when the answers are (quiet hours are not built yet). What a plugin has
//! next (`notifications/jarvis/upcoming`) and reads of the weather
//! (`notifications/jarvis/weather`) need the same right.

use std::collections::HashSet;
use std::sync::Arc;

use jarvis_protocol::{
    Event, Notice, NoticeAction, NoticeId, PluginId, PluginNotice, PluginNoticeMessage,
};
use tokio::sync::mpsc;
use uuid::Uuid;

use crate::events::EventBus;
use crate::upcoming::Upcoming;
use crate::weather::WeatherBoard;

/// Whether the answers are said aloud (`voice.output`, EF-14), read at
/// each spoken notice: the orchestrator's setting, given by the application.
pub type VoiceOutput = Arc<dyn Fn() -> bool + Send + Sync>;

/// A notice's longest text, in characters, in each language
/// (`PluginNotice::text`).
const TEXT_CHARS: usize = 300;

/// A notice's most buttons (`PluginNotice::actions`).
const ACTIONS: usize = 3;

/// Publishes the plugins' notices on the bus.
pub(crate) struct NoticeRelay {
    bus: EventBus,
    /// The plugins with the `notify` right.
    allowed: HashSet<PluginId>,
    voice_output: VoiceOutput,
    upcoming: Upcoming,
    weather: WeatherBoard,
}

impl NoticeRelay {
    /// A relay to `bus` for the plugins in `allowed`, showing each notice
    /// in the bus's language.
    pub(crate) fn new(
        bus: EventBus,
        allowed: HashSet<PluginId>,
        voice_output: VoiceOutput,
        upcoming: Upcoming,
        weather: WeatherBoard,
    ) -> Self {
        Self {
            bus,
            allowed,
            voice_output,
            upcoming,
            weather,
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
            tracing::warn!(plugin_id = %plugin_id, "notification of a plugin without the notify right dropped");
            return;
        }
        match message {
            PluginNoticeMessage::Show(notice) => self.show(plugin_id, notice),
            PluginNoticeMessage::Clear(clear) => self.bus.dismiss(tagged(&plugin_id, &clear.tag)),
            PluginNoticeMessage::Upcoming(pushed) => self.upcoming.set(&plugin_id, pushed.next),
            PluginNoticeMessage::Weather(pushed) => self.weather.set(&plugin_id, pushed.reading),
        }
    }

    fn show(&self, plugin_id: PluginId, notice: PluginNotice) {
        let too_long = notice
            .text
            .values()
            .any(|text| text.chars().count() > TEXT_CHARS);
        if too_long || notice.actions.len() > ACTIONS {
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
        let lang = self.bus.language();
        let notice = Notice {
            id,
            plugin_id: Some(plugin_id),
            level: notice.level,
            text: notice.text.get(lang).to_owned(),
            spoken: notice.spoken && (self.voice_output)(),
            actions: notice
                .actions
                .into_iter()
                .map(|action| NoticeAction {
                    label: action.label.get(lang).to_owned(),
                    tool: action.tool,
                    arguments: action.arguments,
                })
                .collect(),
        };
        self.bus.publish(None, Event::Notice { notice });
    }
}

/// The id of `plugin_id`'s notice tagged `tag`.
fn tagged(plugin_id: &PluginId, tag: &str) -> NoticeId {
    NoticeId::new(format!("{plugin_id}/{tag}"))
}

#[cfg(test)]
mod tests;
