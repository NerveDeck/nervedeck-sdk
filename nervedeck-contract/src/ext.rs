//! NerveDeck's extensions to the Stream Deck contract.
//!
//! Rules: an extension is optional; the host announces the ones it handles in the registration info
//! (`nervedeck.extensions`); a plugin sends one only after seeing it announced, so Stream Deck never
//! receives one. Plugins keep working without any of them. Names below are working names (see the
//! migration plan, section 5).

use serde::{Deserialize, Serialize};

/// Extension names, as listed in `nervedeck.extensions`.
pub mod names {
    /// `setActionContent` command + `payload.item` on `keyDown` / `keyUp`: dynamic items shown as a
    /// folder by the host.
    pub const ACTION_CONTENT: &str = "actionContent";
    /// A headless plugin brings hardware: `Devices.Layouts` in the manifest, the `deviceAttach` /
    /// `deviceDetach` / `deviceCommand` commands (answered by `deviceResult`) and the `deviceEvent` event.
    pub const DEVICES: &str = "devices";
    /// A headless plugin brings a device that is only there when it is asked for (a menu on the screen):
    /// `Devices.HostLayouts` and `Devices.OnDemand` in the manifest, and the `summon`, `trigger-up`, `key`
    /// and `dismiss` device events (`nervedeck-protocol`'s `device::on_demand`).
    pub const DEVICES_ON_DEMAND: &str = "devicesOnDemand";
    /// `application.platform` may be `"linux"`; `ApplicationsToMonitor.linux` is honoured.
    pub const LINUX: &str = "linux";
}

/// Command name of the dynamic-content command.
pub const SET_ACTION_CONTENT: &str = "setActionContent";

/// `keyDown` / `keyUp` payload field that carries the picked item's id.
pub const ITEM: &str = "item";

/// Most items a host is expected to show for one key. Hosts may cut a longer list.
pub const MAX_ITEMS: usize = 16;

/// One dynamic item, shown by the host like a small key inside a folder.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ContentItem {
    /// Stable id inside this key's list; echoed back in `payload.item`.
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Same format as `setImage` (a data URL, base64 image or SVG).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<u32>,
}
