//! The popups the plugins show (ADR-0067): `popup.shown` publishes
//! one, `popup.closed` ends it, from the user's `popup.close` or the core.

use jarvis_protocol::{Event, PluginId, PopupId, PopupSurface, PrivacyNote};
use uuid::Uuid;

use super::EventBus;

impl EventBus {
    /// Shows `surface` for `plugin_id`, whose data and declaration the caller
    /// checked ([`PluginHost::show_popup`](crate::PluginHost::show_popup)).
    /// Returns its id, to close it.
    #[must_use]
    pub(crate) fn show_popup(
        &self,
        plugin_id: PluginId,
        surface: PopupSurface,
        privacy: PrivacyNote,
    ) -> PopupId {
        let popup_id = PopupId::new(Uuid::now_v7().to_string());
        self.publish(
            None,
            Event::PopupShown {
                popup_id: popup_id.clone(),
                plugin_id,
                surface,
                privacy,
            },
        );
        popup_id
    }

    /// Closes the popup `popup_id` (`popup.close`): `popup.closed` follows, so
    /// every client hides it. A popup already closed, or never shown, changes
    /// nothing: a click racing another client is not an error.
    pub fn close_popup(&self, popup_id: PopupId) {
        let mut state = self.inner.state.lock();
        if state.current.has_popup(&popup_id) {
            self.publish_locked(&mut state, None, Event::PopupClosed { popup_id });
        }
    }
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{LookMode, LookRect, ScreenLookPopup};

    use super::{Event, EventBus, PluginId, PopupId, PopupSurface, PrivacyNote};

    fn look() -> PopupSurface {
        PopupSurface::ScreenLook(ScreenLookPopup {
            mode: LookMode::Screen,
            area: LookRect {
                x: 0,
                y: 0,
                width: 10,
                height: 10,
            },
            exchange: None,
        })
    }

    #[test]
    fn a_popup_is_shown_once_then_closed_once() {
        let bus = EventBus::new();
        let mut events = bus.subscribe();
        let id = bus.show_popup(
            PluginId::new("jarvis.screen"),
            look(),
            PrivacyNote::AnalyzedLocallyNotSaved,
        );
        let shown = events.try_recv().unwrap();
        assert_eq!(shown.turn_id, None);
        assert!(matches!(
            shown.event,
            Event::PopupShown { popup_id, privacy: PrivacyNote::AnalyzedLocallyNotSaved, .. }
                if popup_id == id
        ));

        bus.close_popup(id.clone());
        assert_eq!(
            events.try_recv().unwrap().event,
            Event::PopupClosed {
                popup_id: id.clone()
            }
        );
        // Closed already, or by another client: nothing published.
        bus.close_popup(id);
        bus.close_popup(PopupId::new("never-shown"));
        assert!(events.try_recv().is_err());
    }

    #[test]
    fn two_popups_have_two_ids() {
        let bus = EventBus::new();
        let show = || {
            bus.show_popup(
                PluginId::new("jarvis.screen"),
                look(),
                PrivacyNote::NothingSent,
            )
        };
        assert_ne!(show(), show());
    }
}
