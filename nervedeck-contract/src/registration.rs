//! Startup: command-line parameters, the `-info` JSON, and the first message a plugin sends.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The register message a plugin sends right after connecting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Register {
    /// The `-registerEvent` parameter, verbatim.
    pub event: String,
    /// The `-pluginUUID` parameter, verbatim.
    pub uuid: String,
}

/// What the host passes on the command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Params {
    pub port: u16,
    pub plugin_uuid: String,
    pub register_event: String,
    /// The raw `-info` JSON.
    pub info: String,
}

impl Params {
    /// Parse `-port`, `-pluginUUID`, `-registerEvent` and `-info` out of an argument list. Order does
    /// not matter and unknown arguments are ignored (hosts may add some).
    pub fn parse<I: IntoIterator<Item = String>>(args: I) -> Result<Self, String> {
        let (mut port, mut uuid, mut ev, mut info) = (None, None, None, None);
        let mut it = args.into_iter();
        while let Some(a) = it.next() {
            match a.as_str() {
                "-port" => port = it.next(),
                "-pluginUUID" => uuid = it.next(),
                "-registerEvent" => ev = it.next(),
                "-info" => info = it.next(),
                _ => {}
            }
        }
        Ok(Self {
            port: port.ok_or("missing -port")?.parse().map_err(|_| "-port is not a number")?,
            plugin_uuid: uuid.ok_or("missing -pluginUUID")?,
            register_event: ev.ok_or("missing -registerEvent")?,
            info: info.ok_or("missing -info")?,
        })
    }

    pub fn register(&self) -> Register {
        Register { event: self.register_event.clone(), uuid: self.plugin_uuid.clone() }
    }

    pub fn info(&self) -> Result<RegistrationInfo, serde_json::Error> {
        serde_json::from_str(&self.info)
    }
}

/// The `-info` JSON. Fields the docs mark required stay required; the rest tolerate absence, so a
/// host that sends less (or more) still parses.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RegistrationInfo {
    pub application: Application,
    #[serde(default)]
    pub colors: Option<Colors>,
    #[serde(default, rename = "devicePixelRatio")]
    pub device_pixel_ratio: Option<f64>,
    #[serde(default)]
    pub devices: Vec<DeviceEntry>,
    pub plugin: PluginInfo,
    /// NerveDeck's announcement. **Absent in Stream Deck.** A plugin uses an extension only when this
    /// is present and lists it ([`crate::ext`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nervedeck: Option<HostAnnouncement>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Application {
    #[serde(default)]
    pub font: String,
    #[serde(default)]
    pub language: String,
    /// Stream Deck documents `"mac"` and `"windows"`. NerveDeck also sends `"linux"`.
    pub platform: String,
    #[serde(default, rename = "platformVersion")]
    pub platform_version: String,
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Colors {
    #[serde(rename = "buttonMouseOverBackgroundColor")]
    pub button_mouse_over_background_color: String,
    #[serde(rename = "buttonPressedBackgroundColor")]
    pub button_pressed_background_color: String,
    #[serde(rename = "buttonPressedBorderColor")]
    pub button_pressed_border_color: String,
    #[serde(rename = "buttonPressedTextColor")]
    pub button_pressed_text_color: String,
    #[serde(rename = "highlightColor")]
    pub highlight_color: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeviceEntry {
    pub id: String,
    pub name: String,
    pub size: Size,
    #[serde(rename = "type")]
    pub kind: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Size {
    pub columns: u32,
    pub rows: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginInfo {
    pub uuid: String,
    pub version: String,
}

/// Present only when the host is NerveDeck.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HostAnnouncement {
    pub version: String,
    /// Extension names the host handles ([`crate::ext::names`]).
    #[serde(default)]
    pub extensions: Vec<String>,
    /// Anything else the host wants to tell plugins; ignored by default.
    #[serde(flatten)]
    pub rest: serde_json::Map<String, Value>,
}

impl RegistrationInfo {
    /// Whether the host announced extension `name`.
    pub fn has_extension(&self, name: &str) -> bool {
        self.nervedeck.as_ref().is_some_and(|b| b.extensions.iter().any(|e| e == name))
    }
}
