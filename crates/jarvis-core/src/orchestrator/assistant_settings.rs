//! The orchestrator answers the model's `settings.get` and `settings.set`
//! (JAR-192). A change goes the way the HUD's does (`settings.update`,
//! `voice.output`, `theme.select`, `profile.select`, `shortcut.set`), with
//! its checks and its record; a notice then says what changed and how to
//! undo it.

use std::sync::{Arc, Weak};

use async_trait::async_trait;
use jarvis_protocol::{
    CommandOutcome, Event, EventEnvelope, Lang, ModelProfileId, NoticeLevel, Theme, TurnId,
    TurnStatus,
};
use serde_json::{Map, Value, json};
use tokio::sync::broadcast::{self, error::RecvError};
use tracing::Instrument;

use super::Orchestrator;
use super::profile_switch::Asked;
use crate::events::Delivery;
use crate::settings_tool::{
    Change, NewValue, SETTINGS, Setting, SettingsControl, SettingsLink, ShortcutKeys, Target,
    with_core,
};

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

    /// Ends the pending profile change if no later request replaced revision
    /// `seen`; `false` when one did, so the waiting task applies it.
    fn finish_pending(&self, seen: u64) -> bool {
        self.pending_profile.lock().finish(seen)
    }

    /// Switches the profile once `turn_id` has answered: a switch restarts
    /// the model, which still has this answer to give. An answer that does
    /// not end normally (interrupted, failed) leaves the profile.
    ///
    /// The target is read from the pending request, not from this call: the
    /// last profile asked for in the answer wins, and one task waits for it
    /// (JAR-208).
    ///
    /// Not through `profile.select`, which first stops what runs and what is
    /// being said: here the answer is still sounding, and a request made
    /// meanwhile is let finish too.
    fn switch_after(self: Arc<Self>, turn_id: TurnId, setting: &'static Setting) {
        // Subscribed while the turn waits for this call: its end cannot be
        // missed.
        let mut events = self.bus.subscribe();
        let task = async move {
            if ended(&mut events, &turn_id).await != Some(TurnStatus::Done) {
                self.pending_profile.lock().cancel();
                tracing::info!("the answer did not end: the profile stays");
                return;
            }
            let before = json!(self.profiles.active().name);
            let mut waited = turn_id;
            loop {
                // Held until the switch is accepted, so no turn starts on a
                // model about to stop.
                let running = self.running.lock().await;
                let next = running
                    .as_ref()
                    .filter(|next| next.is_live() && next.turn_id != waited)
                    .map(|next| next.turn_id.clone());
                if let Some(next) = next {
                    drop(running);
                    waited = next;
                    if ended(&mut events, &waited).await.is_none() {
                        self.pending_profile.lock().cancel();
                        return;
                    }
                    continue;
                }
                // The last profile asked for, or none when a later request
                // cancelled the change.
                let (target, revision) = self.pending_profile.lock().target();
                let Some(profile) = target else {
                    if self.finish_pending(revision) {
                        return;
                    }
                    continue;
                };
                // Switched meanwhile from the HUD: nothing to do, and no
                // `profile.changed` would follow.
                if self.profiles.active().name == profile {
                    if self.finish_pending(revision) {
                        return;
                    }
                    continue;
                }
                if let Err(error) = self.profiles.select(&profile).await {
                    tracing::warn!(%error, "the profile did not change");
                    let lang = self.settings().language;
                    self.bus
                        .notify(NoticeLevel::Warning, profile_refused(lang), Delivery::Shown);
                    if self.finish_pending(revision) {
                        return;
                    }
                    continue;
                }
                // Said once the new model runs; a switch that fails is told by
                // the profiles themselves.
                if !switched(&mut events, &profile).await {
                    if self.finish_pending(revision) {
                        return;
                    }
                    continue;
                }
                // A later request replaced this one: apply it.
                if !self.finish_pending(revision) {
                    continue;
                }
                self.tell_changed(setting, &before, &json!(profile));
                return;
            }
        };
        tokio::spawn(task.in_current_span());
    }
}

/// How `turn_id` ended; `None` when its end was not seen.
async fn ended(
    events: &mut broadcast::Receiver<EventEnvelope>,
    turn_id: &TurnId,
) -> Option<TurnStatus> {
    loop {
        match events.recv().await {
            Ok(envelope) if envelope.turn_id.as_ref() == Some(turn_id) => {
                if let Event::TurnEnded { status, .. } = envelope.event {
                    return Some(status);
                }
            }
            Ok(_) => {}
            Err(RecvError::Lagged(_) | RecvError::Closed) => return None,
        }
    }
}

/// Whether the switch to `profile` happened: `profile.changed`, or the
/// profiles' error notice when it did not.
async fn switched(
    events: &mut broadcast::Receiver<EventEnvelope>,
    profile: &ModelProfileId,
) -> bool {
    loop {
        match events.recv().await.map(|envelope| envelope.event) {
            Ok(Event::ProfileChanged { profile: now }) => return &now == profile,
            Ok(Event::Notice { notice }) if notice.level == NoticeLevel::Error => return false,
            Ok(_) | Err(RecvError::Lagged(_)) => {}
            Err(RecvError::Closed) => return false,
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

    async fn apply(self: Arc<Self>, turn_id: TurnId, change: Change) -> Result<String, String> {
        let Change {
            setting,
            value,
            after,
        } = change;
        let before = self.value_in(&self.settings_json(), setting);
        // A profile change is compared with the request already pending, not
        // the profile in use: its own arm answers, and asking for the one in
        // use again cancels an earlier change (JAR-208).
        if before == after && !matches!(&value, NewValue::Profile(_)) {
            return Ok(format!("{} is already {after}", setting.key));
        }
        match value {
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
                let (asked, start) = self.pending_profile.lock().ask(&active, &profile);
                if start {
                    Arc::clone(&self).switch_after(turn_id, setting);
                }
                return Ok(match asked {
                    Asked::Switching => {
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
        Ok(format!("{} was {before}, now {after}", setting.key))
    }
}

/// A value as a notice writes it.
fn written(lang: Lang, value: &Value) -> String {
    match (value, lang) {
        (Value::Bool(true), Lang::Fr) => "activé".to_owned(),
        (Value::Bool(false), Lang::Fr) => "désactivé".to_owned(),
        (Value::Bool(true), Lang::En) => "on".to_owned(),
        (Value::Bool(false), Lang::En) => "off".to_owned(),
        (Value::Null, Lang::Fr) => "par défaut".to_owned(),
        (Value::Null, Lang::En) => "default".to_owned(),
        (Value::String(text), _) => text.clone(),
        (other, _) => other.to_string(),
    }
}

/// The notice of a change the model made.
fn changed(lang: Lang, setting: &Setting, before: &Value, after: &Value) -> String {
    // The theme's two values are read by the user, not only by the model.
    let said = |value: &Value| match (setting.target, lang, value.as_str()) {
        (Target::Appearance, Lang::Fr, Some("dark")) => "sombre".to_owned(),
        (Target::Appearance, Lang::Fr, Some("light")) => "clair".to_owned(),
        _ => written(lang, value),
    };
    let (before, after) = (said(before), said(after));
    match lang {
        Lang::Fr => format!(
            "Réglage changé : {name}, {before} → {after}. Pour revenir en arrière, demande-moi \
             de remettre « {before} », ou passe par les Réglages.",
            name = setting.fr
        ),
        Lang::En => format!(
            "Setting changed: {name}, {before} → {after}. To undo it, ask me to put \
             \"{before}\" back, or use the settings screen.",
            name = setting.en
        ),
    }
}

fn profile_refused(lang: Lang) -> String {
    match lang {
        Lang::Fr => "Je n'ai pas pu changer de profil du modèle.".to_owned(),
        Lang::En => "I could not switch the model profile.".to_owned(),
    }
}
