//! Hardware devices behind a plugin (feature [`device`](crate::features::DEVICE)).
//!
//! A device plugin (a USB deck, say) has no actions of its own. Its manifest declares the profile
//! layouts its devices use (`device.profile_types`); at run time it tells the host which devices
//! are plugged in and relays what their users do, and the host answers with what the device
//! shows. To the host a device is a client like a phone: the commands are the phone's
//! (`deck_view_open`, `deck_view_intent`), the events are the phone's (`deck-view`, `deck-tiles`,
//! `theme`), and the plugin turns them into pixels and the device's own input into intents.
//!
//! Plugin → host: the `device_attach`, `device_detach` and `device_command` host calls
//! ([`crate::host_calls`]). Host → plugin: [`DeviceEvent`] frames.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[cfg(feature = "schema")]
use schemars::JsonSchema;

/// `params` of the `device_attach` host call.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct DeviceAttach {
    /// Stable for one physical device across plugging and restarts (its serial number, normally):
    /// the host keeps the device's profile settings under it.
    pub device_id: String,
    /// The `id` of one of the manifest's `Devices.Layouts`; the host's profile type is then
    /// `<plugin id>:<layout>`. Or one of its `Devices.HostLayouts`, which is the profile type itself.
    pub layout: String,
    /// What the user sees in Devices: the model's name, e.g. what the plugin calls the device.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// The device model, for logs and the Devices card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}

/// `params` of the `device_command` host call.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct DeviceCommand {
    /// A device attached before.
    pub device_id: String,
    /// `deck_view_open` (the device wants its deck: it then gets `deck-view` / `deck-tiles` events),
    /// `deck_view_intent`, or an on-demand device's `deck_view_close`. Others are refused.
    pub cmd: String,
    /// The command's params. A `deck_view_open` names the grid (`cols`, `rows`). A `deck_view_intent` is
    /// what the user did, in the contract's own events: `{"event": "keyDown", "payload": {"region":
    /// "keys", "coordinates": {"column": 0, "row": 0}}}`, then the same with `keyUp`; `dialRotate` (with
    /// `ticks`), `dialDown`, `dialUp` and `touchTap` for a dial or a key that holds one. Or
    /// `{"intent": "back"}`, `{"intent": "select_profile", "profile"}`, `{"intent": "swipe", "dir"}`.
    #[serde(default)]
    pub params: Value,
}

/// An image a device event names, once per image the device does not have yet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct DeviceAsset {
    /// What the event's tiles call it.
    pub id: String,
    /// `image/png` (an icon, or a frames atlas).
    pub mime: String,
    /// The image file's bytes, base64.
    pub data: String,
}

/// The body of the `device_event` frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct DeviceEvent {
    pub device_id: String,
    /// `deck-view`, `deck-tiles` or `theme`: the events a phone gets. An on-demand device also gets
    /// those of [`on_demand`].
    pub event: String,
    /// The event's payload, as a phone gets it.
    #[serde(default)]
    pub payload: Value,
    /// The images the payload names that this device does not have yet.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assets: Vec<DeviceAsset>,
}

/// Devices that are only there when they are asked for: a menu on the screen (extension
/// `devicesOnDemand`, `Devices.OnDemand` in the manifest).
///
/// The host owns the shortcut and the keyboard, the plugin owns the window:
///
/// 1. The shortcut is pressed: the host sends [`SUMMON`](on_demand::SUMMON) and starts passing on the
///    menu's keys.
/// 2. The plugin places its window and sends `deck_view_open` with [`Open`](on_demand::Open) as
///    params. The answer is the view, always at the top level of the profile the host picked.
/// 3. The plugin shows it and sends intents like any device. A key that closes the menu: give the focus
///    back first, then send the intent, then close.
/// 4. The window is gone (a choice, a click outside, [`DISMISS`](on_demand::DISMISS)): the plugin
///    sends `deck_view_close` with [`Close`](on_demand::Close) as params. The host lets go of the keys.
///
/// `session` tells one opening from the next: the plugin sends back the one it was summoned with. An
/// open for a session that is over is refused (don't show the window); a close for one is ignored.
/// A plugin that does not answer a summon or a dismiss within 1.5 seconds is restarted.
pub mod on_demand {
    use super::*;

    /// Device event: open now. Payload: [`Summon`].
    pub const SUMMON: &str = "summon";
    /// Device event: the shortcut that summoned it was released (hold mode only). Payload: [`Session`].
    /// It can come before the view is open.
    pub const TRIGGER_UP: &str = "trigger-up";
    /// Device event: one of the menu's keys, wherever the focus is. Payload: [`Key`].
    pub const KEY: &str = "key";
    /// Device event: close now. Payload: [`Session`]. Answer with `deck_view_close`.
    pub const DISMISS: &str = "dismiss";

    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    #[cfg_attr(feature = "schema", derive(JsonSchema), schemars(rename = "OnDemandSummon"))]
    pub struct Summon {
        pub session: u64,
        /// Held open: releasing the shortcut ([`TRIGGER_UP`]) chooses or closes. False: it stays open.
        pub hold: bool,
        /// The modifiers down now, as Windows virtual key codes (16 Shift, 17 Ctrl, 18 Alt, 91 Win / Cmd
        /// / Super): usually the shortcut's own.
        #[serde(default)]
        pub held_modifiers: Vec<u32>,
    }

    /// The payload of [`TRIGGER_UP`] and [`DISMISS`].
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    #[cfg_attr(feature = "schema", derive(JsonSchema), schemars(rename = "OnDemandSession"))]
    pub struct Session {
        pub session: u64,
    }

    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    #[cfg_attr(feature = "schema", derive(JsonSchema), schemars(rename = "OnDemandKey"))]
    pub struct Key {
        pub session: u64,
        /// The Windows virtual key code: 1 to 8 (row or number pad), the arrows, Enter, Backspace or a
        /// modifier. No other key is passed on; Esc is the host's, which then sends [`DISMISS`].
        pub key: u32,
        pub down: bool,
    }

    /// `params` of an on-demand device's `deck_view_open`, next to `cols` and `rows`.
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    #[cfg_attr(feature = "schema", derive(JsonSchema), schemars(rename = "OnDemandOpen"))]
    pub struct Open {
        pub session: u64,
        /// Where the pointer is, as fractions (0 to 1) of its display's work area, for profile rules that
        /// depend on it. None when the plugin can't tell.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub pointer: Option<(f64, f64)>,
    }

    /// `params` of `deck_view_close`.
    #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
    #[cfg_attr(feature = "schema", derive(JsonSchema), schemars(rename = "OnDemandClose"))]
    pub struct Close {
        pub session: u64,
    }
}

/// One place of a device layout's matrix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub enum Control {
    #[serde(rename = "key")]
    Key,
    /// A hardware dial.
    #[serde(rename = "dial")]
    Dial,
    /// The part of a display strip that shows a dial: the n-th `strip` is the n-th dial's.
    #[serde(rename = "strip")]
    Strip,
    /// Nothing there.
    #[serde(rename = "")]
    Gap,
}

/// A layout a device plugin declares (manifest `device.profile_types[]`): which controls the device
/// has and where. Every layout is made of keys and dials, the dials optionally with a display strip.
/// The host draws the empty controls where the matrix puts them; the plugin draws what is in them.
///
/// A profile of the layout holds one item per control: the keys in reading order, then the dials.
/// A device names a key by its `column` / `row` in the matrix, and a dial by its number as `column`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct LayoutDecl {
    /// The layout's own id; the host's type id is `<plugin id>:<id>`, so two plugins can offer the
    /// same id and stay apart.
    pub id: String,
    /// Shown in the editor and Devices.
    pub label: String,
    /// The rows from the top down, each from the left. A row shorter than the widest is centred.
    pub matrix: Vec<Vec<Control>>,
    /// The device's whole display in px, when its keys and strip are one screen. A background for
    /// the device is cut down to this size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen: Option<Size>,
    /// The display strip alone in px: the size of a background made for the strip only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strip: Option<Size>,
}

/// The `(column, row)` of every `control` of a matrix, in reading order.
pub fn places(matrix: &[Vec<Control>], control: Control) -> Vec<(usize, usize)> {
    matrix.iter().enumerate().flat_map(|(row, r)| r.iter().enumerate().filter(move |(_, c)| **c == control).map(move |(col, _)| (col, row))).collect()
}

/// A size in px.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Size {
    pub w: u32,
    pub h: u32,
}
