//! Plugin -> host commands (docs: `websocket/plugin.mdx`, "Commands").

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ext::ContentItem;
use crate::{JsonObject, Target};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MessagePayload {
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UrlPayload {
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ImagePayload {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<Target>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct TitlePayload {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<Target>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatePayload {
    pub state: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LayoutPayload {
    pub layout: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct TriggerDescriptionPayload {
    #[serde(rename = "longTouch", skip_serializing_if = "Option::is_none")]
    pub long_touch: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub push: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rotate: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub touch: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ProfilePayload {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
}

/// Every command a plugin sends a host. Tagged by `event`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event")]
pub enum Command {
    #[serde(rename = "getGlobalSettings")]
    GetGlobalSettings { context: String, #[serde(skip_serializing_if = "Option::is_none")] id: Option<String> },
    #[serde(rename = "getResources")]
    GetResources { context: String, #[serde(skip_serializing_if = "Option::is_none")] id: Option<String> },
    #[serde(rename = "getSettings")]
    GetSettings { context: String, #[serde(skip_serializing_if = "Option::is_none")] id: Option<String> },
    #[serde(rename = "logMessage")]
    LogMessage { payload: MessagePayload },
    #[serde(rename = "openUrl")]
    OpenUrl { payload: UrlPayload },
    #[serde(rename = "sendToPropertyInspector")]
    SendToPropertyInspector { context: String, payload: Value },
    /// `payload` maps layout item keys to a value or a partial item (see the layout docs).
    #[serde(rename = "setFeedback")]
    SetFeedback { context: String, payload: JsonObject },
    #[serde(rename = "setFeedbackLayout")]
    SetFeedbackLayout { context: String, payload: LayoutPayload },
    #[serde(rename = "setGlobalSettings")]
    SetGlobalSettings { context: String, payload: JsonObject },
    #[serde(rename = "setImage")]
    SetImage { context: String, payload: ImagePayload },
    #[serde(rename = "setResources")]
    SetResources { context: String, payload: std::collections::BTreeMap<String, String> },
    #[serde(rename = "setSettings")]
    SetSettings { context: String, payload: JsonObject },
    #[serde(rename = "setState")]
    SetState { context: String, payload: StatePayload },
    #[serde(rename = "setTitle")]
    SetTitle { context: String, payload: TitlePayload },
    #[serde(rename = "setTriggerDescription")]
    SetTriggerDescription { context: String, payload: TriggerDescriptionPayload },
    #[serde(rename = "showAlert")]
    ShowAlert { context: String },
    #[serde(rename = "showOk")]
    ShowOk { context: String },
    #[serde(rename = "switchToProfile")]
    SwitchToProfile { context: String, device: String, payload: ProfilePayload },

    /// **NerveDeck extension** (`devices`): a device of this headless plugin was plugged in. `payload` is
    /// the device attach description; the host answers with `deviceResult` carrying `id`.
    #[serde(rename = "deviceAttach")]
    DeviceAttach { id: String, payload: Value },
    #[serde(rename = "deviceDetach")]
    DeviceDetach { id: String, payload: Value },
    /// What a device's user asked or did (open its deck, an intent); answered by `deviceResult`.
    #[serde(rename = "deviceCommand")]
    DeviceCommand { id: String, payload: Value },

    /// NerveDeck extension ([`crate::ext::SET_ACTION_CONTENT`]): the dynamic items of a key. Send it
    /// only when the host announced the extension; Stream Deck would not understand it.
    #[serde(rename = "setActionContent")]
    SetActionContent { context: String, payload: ContentPayload },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ContentPayload {
    /// Replaces the previous items wholesale. An empty list clears the content.
    pub items: Vec<ContentItem>,
}
