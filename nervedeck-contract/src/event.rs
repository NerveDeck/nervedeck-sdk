//! Host -> plugin events (docs: `websocket/plugin.mdx`, "Events").

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Controller, Coordinates, JsonObject};
use crate::registration::Size;

/// Information about a device, in `deviceDidConnect` / `deviceDidChange`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub name: String,
    pub size: Size,
    #[serde(rename = "type")]
    pub kind: Option<u32>,
}

/// The payload shared by `willAppear`, `willDisappear`, `didReceiveSettings`, `didReceiveResources`,
/// `keyDown`, `keyUp` and the dial events. Docs describe two shapes (in a multi-action: no
/// coordinates); both parse into this.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ActionPayload {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub controller: Option<Controller>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coordinates: Option<Coordinates>,
    #[serde(default, rename = "isInMultiAction")]
    pub is_in_multi_action: bool,
    #[serde(default)]
    pub resources: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub settings: JsonObject,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<u32>,
    /// `keyDown` / `keyUp` inside a multi-action.
    #[serde(default, rename = "userDesiredState", skip_serializing_if = "Option::is_none")]
    pub user_desired_state: Option<u32>,
    /// `dialRotate`: signed ticks (negative = anticlockwise).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ticks: Option<i64>,
    /// `dialRotate`: whether the dial was pressed while turning.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pressed: Option<bool>,
    /// `touchTap`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hold: Option<bool>,
    #[serde(default, rename = "tapPos", skip_serializing_if = "Option::is_none")]
    pub tap_pos: Option<[i64; 2]>,
    /// NerveDeck extension: which dynamic-content item a `keyDown` / `keyUp` picked
    /// ([`crate::ext::ITEM`]). Absent from Stream Deck, and absent on an ordinary press.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppPayload {
    pub application: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GlobalSettingsPayload {
    #[serde(default)]
    pub settings: JsonObject,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UrlPayload {
    pub url: String,
}

/// Every event a host sends a plugin. Tagged by `event`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event")]
pub enum Event {
    #[serde(rename = "applicationDidLaunch")]
    ApplicationDidLaunch { payload: AppPayload },
    #[serde(rename = "applicationDidTerminate")]
    ApplicationDidTerminate { payload: AppPayload },
    #[serde(rename = "deviceDidChange")]
    DeviceDidChange { device: String, #[serde(rename = "deviceInfo")] device_info: DeviceInfo },
    #[serde(rename = "deviceDidConnect")]
    DeviceDidConnect { device: String, #[serde(rename = "deviceInfo")] device_info: DeviceInfo },
    #[serde(rename = "deviceDidDisconnect")]
    DeviceDidDisconnect { device: String },
    #[serde(rename = "dialDown")]
    DialDown { action: String, context: String, device: String, payload: ActionPayload },
    #[serde(rename = "dialRotate")]
    DialRotate { action: String, context: String, device: String, payload: ActionPayload },
    #[serde(rename = "dialUp")]
    DialUp { action: String, context: String, device: String, payload: ActionPayload },
    #[serde(rename = "didReceiveDeepLink")]
    DidReceiveDeepLink { payload: UrlPayload },
    #[serde(rename = "didReceiveGlobalSettings")]
    DidReceiveGlobalSettings { #[serde(default)] id: Option<String>, payload: GlobalSettingsPayload },
    /// The property inspector sent a message (`sendToPlugin`).
    #[serde(rename = "sendToPlugin")]
    SendToPlugin { action: String, context: String, payload: Value },
    #[serde(rename = "didReceiveResources")]
    DidReceiveResources { action: String, context: String, device: String, #[serde(default)] id: Option<String>, payload: ActionPayload },
    #[serde(rename = "didReceiveSettings")]
    DidReceiveSettings { action: String, context: String, device: String, #[serde(default)] id: Option<String>, payload: ActionPayload },
    #[serde(rename = "keyDown")]
    KeyDown { action: String, context: String, device: String, payload: ActionPayload },
    #[serde(rename = "keyUp")]
    KeyUp { action: String, context: String, device: String, payload: ActionPayload },
    #[serde(rename = "propertyInspectorDidAppear")]
    PropertyInspectorDidAppear { action: String, context: String, device: String },
    #[serde(rename = "propertyInspectorDidDisappear")]
    PropertyInspectorDidDisappear { action: String, context: String, device: String },
    #[serde(rename = "systemDidWakeUp")]
    SystemDidWakeUp {},
    #[serde(rename = "titleParametersDidChange")]
    TitleParametersDidChange { action: String, context: String, device: String, payload: TitlePayload },
    #[serde(rename = "touchTap")]
    TouchTap { action: String, context: String, device: String, payload: ActionPayload },
    #[serde(rename = "willAppear")]
    WillAppear { action: String, context: String, device: String, payload: ActionPayload },
    #[serde(rename = "willDisappear")]
    WillDisappear { action: String, context: String, device: String, payload: ActionPayload },
    /// **NerveDeck extension** (`devices`): what a device's deck shows (`deck-view`, `deck-tiles`, `theme`,
    /// `assets`), the body of the device event.
    #[serde(rename = "deviceEvent")]
    DeviceEvent { payload: Value },
    /// **NerveDeck extension** (`devices`): the answer to a `deviceAttach` / `deviceDetach` / `deviceCommand`.
    #[serde(rename = "deviceResult")]
    DeviceResult {
        id: String,
        ok: bool,
        #[serde(default)]
        value: Value,
        #[serde(default)]
        error: Option<String>,
    },
    /// An event this version does not know. Ignore it.
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TitlePayload {
    #[serde(flatten)]
    pub base: ActionPayload,
    pub title: String,
    #[serde(rename = "titleParameters")]
    pub title_parameters: TitleParameters,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TitleParameters {
    #[serde(rename = "fontFamily")]
    pub font_family: String,
    #[serde(rename = "fontSize")]
    pub font_size: f64,
    #[serde(rename = "fontStyle")]
    pub font_style: String,
    #[serde(rename = "fontUnderline")]
    pub font_underline: bool,
    #[serde(rename = "showTitle")]
    pub show_title: bool,
    #[serde(rename = "titleAlignment")]
    pub title_alignment: String,
    #[serde(rename = "titleColor")]
    pub title_color: String,
}

impl Event {
    /// The context this event is about, when it is about one action instance.
    pub fn context(&self) -> Option<&str> {
        use Event::*;
        match self {
            DialDown { context, .. } | DialRotate { context, .. } | DialUp { context, .. } | SendToPlugin { context, .. }
            | DidReceiveResources { context, .. } | DidReceiveSettings { context, .. } | KeyDown { context, .. }
            | KeyUp { context, .. } | PropertyInspectorDidAppear { context, .. } | PropertyInspectorDidDisappear { context, .. }
            | TitleParametersDidChange { context, .. } | TouchTap { context, .. } | WillAppear { context, .. }
            | WillDisappear { context, .. } => Some(context),
            _ => None,
        }
    }
}
