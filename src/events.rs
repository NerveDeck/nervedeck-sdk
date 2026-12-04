//! The event types listeners and [`crate::SingletonAction`] receive, named as in Elgato's SDK.

use std::collections::BTreeMap;

pub use nervedeck_contract::event::{ActionPayload, TitleParameters, TitlePayload};
use serde_json::Value;

use crate::stream_deck::actions::{Action, ActionContext, DialAction, KeyAction};
use crate::stream_deck::devices::Device;
use crate::JsonObject;

/// An event about one key or dial: the action, and what the app sent about it.
#[derive(Clone)]
pub struct ActionEvent<A = Action, P = ActionPayload> {
    pub action: A,
    pub payload: P,
}

/// An event that names an action and carries nothing else.
#[derive(Clone)]
pub struct ActionWithoutPayloadEvent<A = Action> {
    pub action: A,
}

pub type WillAppearEvent = ActionEvent;
pub type WillDisappearEvent = ActionEvent<ActionContext>;
pub type DidReceiveSettingsEvent = ActionEvent;
pub type DidReceiveResourcesEvent = ActionEvent;
pub type KeyDownEvent = ActionEvent<KeyAction>;
pub type KeyUpEvent = ActionEvent<KeyAction>;
pub type DialDownEvent = ActionEvent<DialAction>;
pub type DialUpEvent = ActionEvent<DialAction>;
pub type DialRotateEvent = ActionEvent<DialAction>;
pub type TouchTapEvent = ActionEvent<DialAction>;
pub type TitleParametersDidChangeEvent = ActionEvent<Action, TitlePayload>;
pub type PropertyInspectorDidAppearEvent = ActionWithoutPayloadEvent;
pub type PropertyInspectorDidDisappearEvent = ActionWithoutPayloadEvent;

/// The inspector's `sendToPlugin`.
#[derive(Clone)]
pub struct SendToPluginEvent {
    pub action: Action,
    pub payload: Value,
}

#[derive(Clone)]
pub struct DidReceiveGlobalSettingsEvent {
    pub settings: JsonObject,
}

#[derive(Clone)]
pub struct ApplicationEvent {
    pub application: String,
}
pub type ApplicationDidLaunchEvent = ApplicationEvent;
pub type ApplicationDidTerminateEvent = ApplicationEvent;

#[derive(Clone)]
pub struct SystemDidWakeUpEvent;

#[derive(Clone)]
pub struct DidReceiveDeepLinkEvent {
    pub url: DeepLinkUrl,
}

/// The part of a `streamdeck://plugins/message/<uuid>` link after the plugin's UUID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeepLinkUrl {
    pub fragment: String,
    pub href: String,
    pub path: String,
    pub query: String,
    pub query_parameters: BTreeMap<String, String>,
}

impl DeepLinkUrl {
    pub fn parse(url: &str) -> Self {
        let (before_fragment, fragment) = url.split_once('#').unwrap_or((url, ""));
        let (path, query) = before_fragment.split_once('?').unwrap_or((before_fragment, ""));
        let decode = |s: &str| {
            let bytes = s.replace('+', " ").into_bytes();
            let mut out = Vec::with_capacity(bytes.len());
            let mut i = 0;
            while i < bytes.len() {
                let hex = (bytes[i] == b'%').then(|| bytes.get(i + 1..i + 3)).flatten();
                match hex.and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok()) {
                    Some(b) => {
                        out.push(b);
                        i += 3;
                    }
                    None => {
                        out.push(bytes[i]);
                        i += 1;
                    }
                }
            }
            String::from_utf8_lossy(&out).into_owned()
        };
        let query_parameters = query.split('&').filter(|p| !p.is_empty()).map(|p| p.split_once('=').unwrap_or((p, ""))).map(|(k, v)| (decode(k), decode(v))).collect();
        DeepLinkUrl { fragment: fragment.into(), href: url.into(), path: path.into(), query: query.into(), query_parameters }
    }
}

#[derive(Clone)]
pub struct DeviceEvent {
    pub device: Device,
}
pub type DeviceDidConnectEvent = DeviceEvent;
pub type DeviceDidChangeEvent = DeviceEvent;
pub type DeviceDidDisconnectEvent = DeviceEvent;
