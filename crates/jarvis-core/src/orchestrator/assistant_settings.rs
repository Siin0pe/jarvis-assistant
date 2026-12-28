//! The orchestrator answers the model's `settings.get` and `settings.set`.
//! A change goes the way the HUD's does (`settings.update`,
//! `voice.output`, `theme.select`, `profile.select`, `shortcut.set`), with
//! its checks and its record; a notice then says what changed and how to
//! undo it.

use std::sync::{Arc, Weak};

use async_trait::async_trait;
use jarvis_protocol::{
    CommandOutcome, Event, EventEnvelope, HudView, Lang, ModelProfileId, NoticeLevel, Theme,
    TurnId, TurnStatus,
};
use serde_json::{Map, Value, json};
use tokio::sync::broadcast::{self, error::RecvError};
use tokio::sync::watch;
use tracing::Instrument;

use super::Orchestrator;
use super::profile_switch::Asked;
use super::running::Slot;
use crate::events::Delivery;
use crate::settings_tool::{
    Change, DISPLAY_MODE, MINIMAL_VIEW, NewValue, SETTINGS, Setting, SettingsControl, SettingsLink,
    ShortcutKeys, Target, with_core, wording,
};
use crate::ui_show;

impl Orchestrator {
    /// Answers the settings' tools of the loop that holds `link`.
    pub fn answer_settings_tools(self: &Arc<Self>, link: &SettingsLink) {
        let weak: Weak<Self> = Arc::downgrade(self);
        link.bind(weak);
    }

    /// Changes the shortcuts' keys through `keys`, for `settings.set`.
    pub fn bind_shortcuts<K: ShortcutKeys + 'static>(&self, keys: &Arc<K>) {
        let weak: Weak<K> = Arc::downgrade(keys);
        if self.shortcut_keys.set(weak).is_err() {
            tracing::warn!("the shortcuts are already bound");
        }
    }

    /// The value of `setting` in use, as the tools write it, read in
    /// `settings`, the settings in use as JSON.
    fn value_in(&self, settings: &Value, setting: &Setting) -> Value {
        let read = |pointer: &str| {
            // A language with no voice chosen has no entry.
            settings.pointer(pointer).cloned().unwrap_or(Value::Null)
        };
        match setting.target {
            Target::Core(pointer) => read(pointer),
            Target::VoiceOutput => read("/voiceOutput"),
            Target::Appearance => json!(self.bus.theme().appearance),
            Target::Profile => json!(self.profiles.active().name),
            Target::Shortcut(action) => read(&format!("/shortcuts/{}", action.as_str())),
        }
    }

    /// The settings in use as JSON, to read values from.
    fn settings_json(&self) -> Value {
        serde_json::to_value(self.settings()).unwrap_or_else(|err| {
            tracing::error!(error = %err, "the settings cannot be written as JSON");
            Value::Null
        })
    }

    /// Says what changed, and how to undo it.
    fn tell_changed(&self, setting: &Setting, before: &Value, after: &Value) {
        let lang = self.settings().language;
        self.bus.notify(
            NoticeLevel::Info,
            changed(lang, setting, before, after),
            Delivery::Shown,
        );
    }

    /// Shows Jarvis's own window, whose mode or view was just asked for: from the orb,
    /// the change would not be seen. `done` is what the model reads, with
    /// what is shown now.
    fn show_window(&self, done: String) -> String {
        self.bus.publish(
            None,
            Event::UiShow {
                view: HudView::Fullscreen,
            },
        );
        done + ". Jarvis's own window is shown, not the orb: only if the user asked for the small \
                round orb, open it with ui.show."
    }

    /// Opens `view`, asked for as a display mode; the mode in use, `before`,
    /// stays. Returns what the model reads.
    fn show_view(&self, view: HudView, before: &Value) -> String {
        let shown = if view == HudView::Orb {
            "The orb is shown, the large window closed.".to_owned()
        } else {
            ui_show::result(&view, Some(self.settings().display.mode))
        };
        self.bus.publish(None, Event::UiShow { view });
        format!("{shown} displayMode stays {before}.")
    }

    /// Switches the profile once `turn_id` has answered: a switch restarts
    /// the model, which still has this answer to give. An answer that does
    /// not end normally (interrupted, failed) leaves the profile.
    ///
    /// The target is read from the pending request, not from this call: the
    /// last profile asked for wins, and one task waits for it.
    ///
    /// Not through `profile.select`, which first stops what runs and what is
    /// being said: here the answer is still sounding, and a request made
    /// meanwhile is let finish too.
    fn switch_after(self: Arc<Self>, turn_id: TurnId, setting: &'static Setting) {
        // Subscribed while the turn waits for this call: its end cannot be
        // missed.
        let mut events = self.bus.subscribe();
        let task = async move {
            let recorded = |turn: &TurnId| self.shared.lock().status_of(turn);
            let mut waited = turn_id;
            let mut status = ended(&mut events, &waited, recorded).await;
            // The last turn waited for whose end was seen `done`.
            let mut answered = None;
            if status == Some(TurnStatus::Done) {
                answered = Some(waited.clone());
            }
            loop {
                match status {
                    Some(TurnStatus::Done) => {}
                    // The answer that asked did not end: the profile stays.
                    // A later answer's request is still waited for.
                    Some(_) => {
                        if self.pending_profile.lock().abandon(&waited) {
                            tracing::info!("the answer did not end: the profile stays");
                            return;
                        }
                    }
                    None => {
                        self.pending_profile.lock().cancel();
                        return;
                    }
                }
                // Held until the switch is accepted, so no turn starts on a
                // model about to stop.
                let running = self.running.lock().await;
                // Given up, and said: a failed install leaves Jarvis running.
                if running.installing() {
                    drop(running);
                    self.pending_profile.lock().cancel();
                    let lang = self.settings().language;
                    self.bus
                        .notify(NoticeLevel::Warning, profile_refused(lang), Delivery::Shown);
                    return;
                }
                let next = running
                    .live_turn()
                    .filter(|next| next.turn_id != waited)
                    .map(|next| next.turn_id.clone());
                if let Some(next) = next {
                    drop(running);
                    waited = next;
                    status = ended(&mut events, &waited, recorded).await;
                    if status == Some(TurnStatus::Done) {
                        answered = Some(waited.clone());
                    }
                    continue;
                }
                // Judged once: an earlier turn's end says nothing more.
                status = Some(TurnStatus::Done);
                // An interrupted turn still drains: waited for without the
                // lock, so requests go on, then judged again (ADR-0165).
                if !self.draining.is_empty() {
                    drop(running);
                    self.wait_draining().await;
                    continue;
                }
                if self.drop_unanswered(answered.as_ref()) {
                    return;
                }
                let (target, revision) = self.pending_profile.lock().target();
                self.switch_to(target, running, &mut events, setting).await;
                // A later request replaced this one: apply it too.
                if self.pending_profile.lock().finish(revision) {
                    return;
                }
            }
        };
        tokio::spawn(task.in_current_span());
    }

    /// Notes, before the session is replaced, that the turn of the last
    /// profile request did not end `done`: its status goes with the session.
    pub(super) fn settle_pending_switch(&self) {
        let mut pending = self.pending_profile.lock();
        if pending
            .asked_in()
            .is_some_and(|asked| self.ended_without_answer(asked))
        {
            pending.mark_unanswered();
        }
    }

    fn ended_without_answer(&self, turn_id: &TurnId) -> bool {
        self.shared
            .lock()
            .status_of(turn_id)
            .is_some_and(|end| end.is_final() && end != TurnStatus::Done)
    }

    /// Gives the change up when the last request for it, made while an
    /// earlier turn drained, was cut or failed; `answered` is the turn
    /// already seen `done`.
    fn drop_unanswered(&self, answered: Option<&TurnId>) -> bool {
        let mut pending = self.pending_profile.lock();
        let Some(asked) = pending.asked_in().cloned() else {
            return false;
        };
        if answered == Some(&asked) {
            return false;
        }
        let dropped = (pending.is_unanswered() || self.ended_without_answer(&asked))
            && pending.abandon(&asked);
        if dropped {
            tracing::info!("the answer did not end: the profile stays");
        }
        dropped
    }

    /// Switches to `target`, holding `running` until the switch is accepted,
    /// then says the change once the new model runs.
    async fn switch_to(
        &self,
        target: Option<ModelProfileId>,
        running: tokio::sync::MutexGuard<'_, Slot>,
        events: &mut broadcast::Receiver<EventEnvelope>,
        setting: &'static Setting,
    ) {
        // None when cancelled, or already switched from the HUD: no
        // `profile.changed` would follow.
        let before = self.profiles.active().name;
        let Some(profile) = target.filter(|target| *target != before) else {
            return;
        };
        // Only what follows this request tells how its switch ends.
        *events = events.resubscribe();
        let accepted = self.profiles.select(&profile).await;
        // Not held while the new model loads: the user can still ask and
        // interrupt.
        drop(running);
        match accepted {
            // Said once the new model runs; a switch that fails is told by
            // the profiles themselves.
            Ok(()) => {
                let active = || self.profiles.active().name;
                let mut switching = self.profiles.switch_running();
                if switch_result(events, &mut switching, &profile, active).await
                    == SwitchResult::Switched
                {
                    self.tell_changed(setting, &json!(before), &json!(profile));
                }
            }
            Err(error) => {
                tracing::warn!(%error, "the profile did not change");
                let lang = self.settings().language;
                self.bus
                    .notify(NoticeLevel::Warning, profile_refused(lang), Delivery::Shown);
            }
        }
    }
}

/// How `turn_id` ended; `None` when its end cannot be known. `recorded`
/// reads its status in the session: its end may have been published before
/// `events` was subscribed to, or be among the events it lagged past.
async fn ended(
    events: &mut broadcast::Receiver<EventEnvelope>,
    turn_id: &TurnId,
    recorded: impl Fn(&TurnId) -> Option<TurnStatus>,
) -> Option<TurnStatus> {
    let mut look = true;
    loop {
        if look {
            let status = recorded(turn_id)?;
            if status.is_final() {
                return Some(status);
            }
            look = false;
        }
        match events.recv().await {
            Ok(envelope) if envelope.turn_id.as_ref() == Some(turn_id) => {
                if let Event::TurnEnded { status, .. } = envelope.event {
                    return Some(status);
                }
            }
            Ok(_) => {}
            Err(RecvError::Lagged(_)) => look = true,
            Err(RecvError::Closed) => return None,
        }
    }
}

/// What became of the switch to a profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum SwitchResult {
    /// The new profile runs.
    Switched,
    /// The switch did not happen.
    Refused,
}

/// How the switch to `profile` ended: `profile.changed` when it happened,
/// or the end of the switch with another profile `active`. No notice is
/// read: many say nothing of the switch.
async fn switch_result(
    events: &mut broadcast::Receiver<EventEnvelope>,
    running: &mut watch::Receiver<bool>,
    profile: &ModelProfileId,
    active: impl Fn() -> ModelProfileId,
) -> SwitchResult {
    let of = |now: &ModelProfileId| {
        if now == profile {
            SwitchResult::Switched
        } else {
            SwitchResult::Refused
        }
    };
    loop {
        tokio::select! {
            // A switch publishes before it ends: its event is read first.
            biased;
            envelope = events.recv() => match envelope.map(|envelope| envelope.event) {
                Ok(Event::ProfileChanged { profile: now }) => return of(&now),
                Ok(_) | Err(RecvError::Lagged(_)) => {}
                Err(RecvError::Closed) => return SwitchResult::Refused,
            },
            ended = async { running.wait_for(|running| !running).await.map(|_| ()) } => {
                return match ended {
                    Ok(()) => of(&active()),
                    Err(_) => SwitchResult::Refused,
                };
            }
        }
    }
}

#[async_trait]
impl SettingsControl for Orchestrator {
    async fn read(&self) -> String {
        let in_use = self.settings_json();
        let mut settings = Map::new();
        for setting in SETTINGS {
            let value = self.value_in(&in_use, setting);
            let mut entry = json!({ "value": value, "takes": setting.takes });
            if setting.needs_card {
                entry["needsUserApproval"] = json!(true);
            }
            settings.insert(setting.key.to_owned(), entry);
        }
        let (devices, listed) = tokio::join!(self.voice.input_devices(), self.voice.voices());
        let microphones: Vec<Value> = devices
            .into_iter()
            .map(|device| json!({ "id": device.id, "name": device.name }))
            .collect();
        // Unreadable voices are said so, never shown as « no voice ».
        let voices = match listed {
            Ok(voices) => json!(voices),
            Err(error) => {
                tracing::warn!(%error, "cannot list the voices");
                json!({ "error": "the voices cannot be read" })
            }
        };
        let profiles: Vec<ModelProfileId> = self
            .profiles
            .all()
            .into_iter()
            .map(|profile| profile.name)
            .collect();
        json!({
            "settings": settings,
            "microphones": microphones,
            "voices": voices,
            "profiles": profiles,
        })
        .to_string()
    }

    fn current(&self, setting: &Setting) -> Value {
        self.value_in(&self.settings_json(), setting)
    }

    async fn apply(self: Arc<Self>, turn_id: TurnId, change: Change) -> Result<String, String> {
        let Change {
            setting,
            value,
            after,
        } = change;
        let before = self.current(setting);
        // Asked from the orb, neither would be seen.
        let displays = [DISPLAY_MODE, MINIMAL_VIEW].contains(&setting.target);
        // Not for the profile, which changes after the answer: asking for the
        // one in use cancels a pending change.
        if before == after && !matches!(&value, NewValue::Profile(_)) {
            let already = format!("{} is already {after}", setting.key);
            return Ok(if displays {
                self.show_window(already)
            } else {
                already
            });
        }
        match value {
            NewValue::View(view) => return Ok(self.show_view(view, &before)),
            NewValue::Core(pointer, value) => {
                let settings = with_core(&self.settings(), pointer, &value)
                    .map_err(|err| format!("{} takes {}: {err}", setting.key, setting.takes))?;
                if let CommandOutcome::Rejected { error } = self.update_settings(settings).await {
                    return Err(format!("{} is refused: {error}", setting.key));
                }
            }
            NewValue::VoiceOutput(enabled) => {
                self.apply_voice_output(enabled).await;
                self.record_voice_output_apart();
            }
            NewValue::Appearance(appearance) => {
                let theme = Theme {
                    appearance,
                    ..self.bus.theme()
                };
                self.select_theme(theme)
                    .await
                    .map_err(|error| format!("the theme is refused: {error}"))?;
            }
            NewValue::Profile(profile) => {
                if !self.has_profile(&profile) {
                    return Err(format!("there is no model profile {}", profile.as_str()));
                }
                let active = self.profiles.active().name;
                let asked = self.pending_profile.lock().ask(&turn_id, &active, &profile);
                if asked
                    == (Asked::Switching {
                        start_waiting: true,
                    })
                {
                    Arc::clone(&self).switch_after(turn_id, setting);
                }
                return Ok(match asked {
                    Asked::Switching { .. } => {
                        format!("the model switches to {after} once this answer ends")
                    }
                    Asked::Staying => format!("{} is already {after}", setting.key),
                });
            }
            NewValue::Shortcut(action, keys) => {
                let shortcuts = self
                    .shortcut_keys
                    .get()
                    .and_then(Weak::upgrade)
                    .ok_or("the shortcuts cannot be changed here")?;
                shortcuts
                    .set_keys(action, keys)
                    .await
                    .map_err(|error| format!("{} is refused: {error}", setting.key))?;
            }
        }
        self.tell_changed(setting, &before, &after);
        let now = format!("{} was {before}, now {after}", setting.key);
        Ok(if displays { self.show_window(now) } else { now })
    }
}

/// The notice of a change the model made, the values in words, with how to
/// undo it.
fn changed(lang: Lang, setting: &Setting, before: &Value, after: &Value) -> String {
    let (before, after) = (
        wording::said(lang, setting, before),
        wording::said(lang, setting, after),
    );
    let name = wording::name(lang, setting);
    match lang {
        Lang::Fr => {
            let from = wording::from(&before);
            format!(
                "J'ai passé le réglage {name} {from} à {after}. Pour revenir en arrière, \
                 demande-moi de remettre « {before} », ou passe par les Réglages."
            )
        }
        Lang::En => format!(
            "I changed the {name} from {before} to {after}. To undo it, \
             ask me to put \"{before}\" back, or use the settings screen."
        ),
    }
}

fn profile_refused(lang: Lang) -> String {
    match lang {
        Lang::Fr => "Je n'ai pas pu changer de modèle.".to_owned(),
        Lang::En => "I could not switch the model.".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A turn can end before the task that waits for it subscribes, since
    /// the core closes an interrupted turn without its tools (ADR-0165).
    #[tokio::test]
    async fn an_end_published_before_the_subscription_is_read_in_the_session() {
        let bus = crate::events::EventBus::new();
        let mut events = bus.subscribe();
        let turn = TurnId::new("t1");
        let seen = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            ended(&mut events, &turn, |_| Some(TurnStatus::Interrupted)),
        )
        .await;
        assert_eq!(seen, Ok(Some(TurnStatus::Interrupted)));
    }

    /// Jarvis's own error notices, as for a plugin given up, say nothing of
    /// a switch: its `profile.changed` still makes it a success.
    #[tokio::test]
    async fn an_error_notice_does_not_make_the_switch_fail() {
        let bus = crate::events::EventBus::new();
        let mut events = bus.subscribe();
        let (_running, mut switching) = watch::channel(true);
        let profile = ModelProfileId::new("light");
        bus.notify(
            NoticeLevel::Error,
            "the plugin failed".to_owned(),
            Delivery::Shown,
        );
        bus.publish(
            None,
            Event::ProfileChanged {
                profile: profile.clone(),
            },
        );
        let result = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            switch_result(&mut events, &mut switching, &profile, || {
                ModelProfileId::new("standard")
            }),
        )
        .await;
        assert_eq!(result, Ok(SwitchResult::Switched));
    }

    #[tokio::test]
    async fn a_switch_that_ends_on_another_profile_is_refused() {
        let bus = crate::events::EventBus::new();
        let mut events = bus.subscribe();
        let (running, mut switching) = watch::channel(true);
        running.send_replace(false);
        let profile = ModelProfileId::new("light");
        let result = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            switch_result(&mut events, &mut switching, &profile, || {
                ModelProfileId::new("standard")
            }),
        )
        .await;
        assert_eq!(result, Ok(SwitchResult::Refused));
    }

    /// The English notice of `key` changing from `before` to `after`.
    fn notice(key: &str, before: &Value, after: &Value) -> String {
        let setting = SETTINGS
            .iter()
            .find(|setting| setting.key == key)
            .unwrap_or_else(|| panic!("{key} is not a setting"));
        changed(Lang::En, setting, before, after)
    }

    #[test]
    fn the_english_notice_offers_each_listening_settings_undo_exactly() {
        for (key, before, after, expected) in [
            (
                "idleTimeoutMs",
                json!(8_000),
                json!(4_000),
                "I changed the wait after \"Jarvis\" from 8 seconds to 4 seconds. To undo it, ask me to put \"8 seconds\" back, or use the settings screen.",
            ),
            (
                "followUpMs",
                json!(20_000),
                json!(30_000),
                "I changed the listening after an answer from 20 seconds to 30 seconds. To undo it, ask me to put \"20 seconds\" back, or use the settings screen.",
            ),
            (
                "autoPauseMs",
                json!(60_000),
                json!(120_000),
                "I changed the return to rest from 60 seconds to 120 seconds. To undo it, ask me to put \"60 seconds\" back, or use the settings screen.",
            ),
            (
                "autoPauseMs",
                json!(3_600_000),
                json!(300_000),
                "I changed the return to rest from 3600 seconds to 300 seconds. To undo it, ask me to put \"3600 seconds\" back, or use the settings screen.",
            ),
            (
                "echoCancellation",
                json!(true),
                json!(false),
                "I changed the echo cancellation from on to off. To undo it, ask me to put \"on\" back, or use the settings screen.",
            ),
            (
                "shortcutStop",
                json!("Control+Shift+KeyS"),
                json!("Control+Alt+KeyS"),
                "I changed the stop shortcut from Ctrl+Shift+S to Ctrl+Alt+S. To undo it, ask me to put \"Ctrl+Shift+S\" back, or use the settings screen.",
            ),
        ] {
            assert_eq!(notice(key, &before, &after), expected, "{key}");
        }
    }

    #[test]
    fn the_french_notice_names_the_setting_and_both_values() {
        let setting = |key: &str| {
            SETTINGS
                .iter()
                .find(|setting| setting.key == key)
                .unwrap_or_else(|| panic!("{key} is not a setting"))
        };
        assert_eq!(
            changed(
                Lang::Fr,
                setting("followUpMs"),
                &json!(20_000),
                &json!(30_000)
            ),
            "J'ai passé le réglage écoute après une réponse de 20 secondes à 30 secondes. \
             Pour revenir en arrière, demande-moi de remettre « 20 secondes », ou passe par \
             les Réglages."
        );
        // « d' » before a vowel, and keys as the HUD writes them.
        assert_eq!(
            changed(Lang::Fr, setting("memory"), &json!(true), &json!(false)),
            "J'ai passé le réglage mémoire de mes demandes d'activé à désactivé. \
             Pour revenir en arrière, demande-moi de remettre « activé », ou passe par \
             les Réglages."
        );
        let keys = changed(
            Lang::Fr,
            setting("shortcutStop"),
            &json!("Control+Shift+KeyS"),
            &json!("Control+Alt+KeyS"),
        );
        assert!(keys.contains("de Ctrl+Maj+S à Ctrl+Alt+S"), "{keys}");
    }
}
