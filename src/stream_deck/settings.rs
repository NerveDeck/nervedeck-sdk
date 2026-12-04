//! `streamDeck.settings`.

use std::sync::atomic::{AtomicBool, Ordering};

use nervedeck_contract::command::Command;
use nervedeck_contract::event::Event;

use super::{actions, connection, requires_version, Disposable};
use crate::error::{Error, Result};
use crate::events::{ActionEvent, DidReceiveGlobalSettingsEvent, DidReceiveSettingsEvent};
use crate::JsonObject;

static LEGACY: AtomicBool = AtomicBool::new(false);

pub fn use_legacy_settings_behavior() -> bool {
    LEGACY.load(Ordering::SeqCst)
}

/// Legacy: `get_settings` always asks the app, and answers also reach the `on_did_receive_*`
/// listeners. Off (the default) needs Stream Deck 7.1.
pub fn set_use_legacy_settings_behavior(legacy: bool) {
    if LEGACY.swap(legacy, Ordering::SeqCst) != legacy {
        actions::settings_cache().lock().unwrap().clear();
    }
}

pub(crate) fn validate_settings_behavior() -> Result {
    if use_legacy_settings_behavior() {
        return Ok(());
    }
    requires_version(7, 1, "Default onDidReceiveSettings/onDidReceiveGlobalSettings behavior")
}

/// The plugin-wide settings.
pub fn get_global_settings() -> Result<JsonObject> {
    let command = Command::GetGlobalSettings { context: connection().plugin_context(), id: Some(connection().request_id()) };
    match connection().request(&command, |ev| matches!(ev, Event::DidReceiveGlobalSettings { .. }))? {
        Event::DidReceiveGlobalSettings { payload, .. } => Ok(payload.settings),
        _ => Err(Error::msg("The request timed out")),
    }
}

pub fn set_global_settings(settings: JsonObject) {
    connection().send(&Command::SetGlobalSettings { context: connection().plugin_context(), payload: settings });
}

/// Global settings the app sent because they changed (not answers to `get_global_settings`).
pub fn on_did_receive_global_settings(listener: impl Fn(DidReceiveGlobalSettingsEvent) + Send + Sync + 'static) -> Disposable {
    connection().listen(move |d| {
        if let Event::DidReceiveGlobalSettings { id, payload } = &d.event {
            if use_legacy_settings_behavior() || id.is_none() {
                listener(DidReceiveGlobalSettingsEvent { settings: payload.settings.clone() });
            }
        }
    })
}

/// An action's settings changed (in the property inspector).
pub fn on_did_receive_settings(listener: impl Fn(DidReceiveSettingsEvent) + Send + Sync + 'static) -> Disposable {
    connection().listen(move |d| {
        if let Event::DidReceiveSettings { id, payload, .. } = &d.event {
            if use_legacy_settings_behavior() || id.is_none() {
                if let Some(action) = d.action.clone() {
                    listener(ActionEvent { action, payload: payload.clone() });
                }
            }
        }
    })
}
