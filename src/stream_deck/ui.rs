//! `streamDeck.ui`: the property inspector that is open.

use std::sync::Mutex;

use nervedeck_contract::command::Command;
use nervedeck_contract::event::Event;
use serde_json::Value;

use super::actions::Action;
use super::{connection, Disposable};
use crate::events::*;

/// The inspector's action and how many times it has been reported open.
static CURRENT: Mutex<Option<(Action, u32)>> = Mutex::new(None);

pub(crate) fn receive(event: &Event, action: Option<&Action>) {
    let Some(action) = action else { return };
    let mut current = CURRENT.lock().unwrap();
    let same = current.as_ref().is_some_and(|(a, _)| a.id() == action.id() && a.manifest_id() == action.manifest_id());
    match event {
        Event::PropertyInspectorDidAppear { .. } => match current.as_mut() {
            Some((_, n)) if same => *n += 1,
            _ => *current = Some((action.clone(), 1)),
        },
        Event::PropertyInspectorDidDisappear { .. } if same => {
            if let Some((_, n)) = current.as_mut() {
                *n -= 1;
                if *n == 0 {
                    *current = None;
                }
            }
        }
        _ => {}
    }
}

/// The action whose inspector is visible.
pub fn action() -> Option<Action> {
    CURRENT.lock().unwrap().as_ref().map(|(a, _)| a.clone())
}

/// Send to the visible inspector; nothing happens when none is open.
pub fn send_to_property_inspector(payload: Value) {
    if let Some(a) = action() {
        connection().send(&Command::SendToPropertyInspector { context: a.id().to_string(), payload });
    }
}

pub fn on_did_appear(listener: impl Fn(PropertyInspectorDidAppearEvent) + Send + Sync + 'static) -> Disposable {
    connection().listen(move |d| {
        if let (Event::PropertyInspectorDidAppear { .. }, Some(a)) = (&d.event, &d.action) {
            listener(ActionWithoutPayloadEvent { action: a.clone() });
        }
    })
}

pub fn on_did_disappear(listener: impl Fn(PropertyInspectorDidDisappearEvent) + Send + Sync + 'static) -> Disposable {
    connection().listen(move |d| {
        if let (Event::PropertyInspectorDidDisappear { .. }, Some(a)) = (&d.event, &d.action) {
            listener(ActionWithoutPayloadEvent { action: a.clone() });
        }
    })
}

pub fn on_send_to_plugin(listener: impl Fn(SendToPluginEvent) + Send + Sync + 'static) -> Disposable {
    connection().listen(move |d| {
        if let (Event::SendToPlugin { payload, .. }, Some(a)) = (&d.event, &d.action) {
            listener(SendToPluginEvent { action: a.clone(), payload: payload.clone() });
        }
    })
}
