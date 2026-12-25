//! `manifest.json` (docs: `references/manifest.mdx`; types follow the open schemas package).
//!
//! Parsing is lenient: required fields stay required, unknown fields are ignored and kept out of the
//! way, so a manifest for a newer SDK version still loads. Extension fields are marked.

use serde::{Deserialize, Serialize};

use crate::Controller;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Manifest {
    #[serde(default, rename = "$schema", skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,
    #[serde(rename = "UUID")]
    pub uuid: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub actions: Vec<Action>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub category_icon: Option<String>,
    #[serde(default)]
    pub code_path: String,
    #[serde(default)]
    pub code_path_mac: Option<String>,
    #[serde(default)]
    pub code_path_win: Option<String>,
    /// **Extension** (Stream Deck documents only mac and windows code paths).
    #[serde(default)]
    pub code_path_linux: Option<String>,
    #[serde(default)]
    pub nodejs: Option<Nodejs>,
    #[serde(default, rename = "OS")]
    pub os: Vec<Os>,
    #[serde(default)]
    pub software: Option<Software>,
    #[serde(default, rename = "SDKVersion")]
    pub sdk_version: Option<u32>,
    #[serde(default)]
    pub property_inspector_path: Option<String>,
    #[serde(default)]
    pub applications_to_monitor: Option<ApplicationMonitoring>,
    #[serde(default)]
    pub profiles: Vec<Profile>,
    #[serde(default, rename = "URL")]
    pub url: Option<String>,
    #[serde(default, rename = "SupportURL")]
    pub support_url: Option<String>,
    /// **Extension.** Hardware a headless plugin brings: the profile layouts its devices use.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub devices: Option<Devices>,
}

/// The `Devices` manifest block (NerveDeck extension): `Layouts` are layout declarations, kept as JSON
/// here and typed by `nervedeck-protocol`'s `device::LayoutDecl`. `HostLayouts` names layouts the host
/// itself has (`radial`), whose profiles belong to no plugin.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
pub struct Devices {
    #[serde(default)]
    pub layouts: Vec<serde_json::Value>,
    /// (`devicesOnDemand`) Layouts of the host this plugin's devices can show.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub host_layouts: Vec<String>,
    /// (`devicesOnDemand`) The devices open when the host summons them and close again.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub on_demand: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Action {
    #[serde(rename = "UUID")]
    pub uuid: String,
    pub name: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub tooltip: Option<String>,
    /// Absent means `["Keypad"]`.
    #[serde(default)]
    pub controllers: Option<Vec<Controller>>,
    #[serde(default)]
    pub states: Vec<State>,
    #[serde(default)]
    pub encoder: Option<Encoder>,
    #[serde(default, rename = "OS")]
    pub os: Option<Vec<String>>,
    #[serde(default)]
    pub property_inspector_path: Option<String>,
    #[serde(default)]
    pub disable_automatic_states: Option<bool>,
    #[serde(default)]
    pub supported_in_multi_actions: Option<bool>,
    #[serde(default)]
    pub user_title_enabled: Option<bool>,
    #[serde(default)]
    pub visible_in_actions_list: Option<bool>,
}

impl Action {
    pub fn controllers(&self) -> Vec<Controller> {
        self.controllers.clone().unwrap_or_else(|| vec![Controller::Keypad])
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
pub struct State {
    #[serde(default)]
    pub image: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub show_title: Option<bool>,
    #[serde(default)]
    pub title_color: Option<String>,
    #[serde(default)]
    pub title_alignment: Option<String>,
    #[serde(default)]
    pub font_family: Option<String>,
    #[serde(default)]
    pub font_size: Option<u32>,
    #[serde(default)]
    pub font_style: Option<String>,
    #[serde(default)]
    pub font_underline: Option<bool>,
    #[serde(default)]
    pub multi_action_image: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Encoder {
    #[serde(default, rename = "Icon")]
    pub icon: Option<String>,
    #[serde(default, rename = "StackColor")]
    pub stack_color: Option<String>,
    #[serde(default, rename = "TriggerDescription")]
    pub trigger_description: Option<TriggerDescriptions>,
    #[serde(default)]
    pub background: Option<String>,
    /// A built-in layout id (`$A0`, `$A1`, `$B1`, `$B2`, `$C1`, `$X1`) or a path to a layout JSON.
    #[serde(default)]
    pub layout: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "PascalCase")]
pub struct TriggerDescriptions {
    #[serde(default)]
    pub long_touch: Option<String>,
    #[serde(default)]
    pub push: Option<String>,
    #[serde(default)]
    pub rotate: Option<String>,
    #[serde(default)]
    pub touch: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Nodejs {
    pub version: String,
    #[serde(default)]
    pub debug: Option<String>,
}

/// `Platform` is `"mac"` or `"windows"` in Stream Deck; `"linux"` is a NerveDeck extension.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Os {
    pub platform: String,
    #[serde(default)]
    pub minimum_version: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Software {
    pub minimum_version: String,
}

/// Programs to watch; `linux` is a NerveDeck extension.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ApplicationMonitoring {
    #[serde(default)]
    pub mac: Vec<String>,
    #[serde(default)]
    pub windows: Vec<String>,
    #[serde(default)]
    pub linux: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Profile {
    pub name: String,
    #[serde(default)]
    pub device_type: Option<u32>,
    #[serde(default)]
    pub readonly: Option<bool>,
    #[serde(default)]
    pub auto_install: Option<bool>,
    #[serde(default)]
    pub dont_auto_switch_when_installed: Option<bool>,
}

impl Manifest {
    pub fn parse(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }

    /// The code path for `platform` (`"mac"`, `"windows"`, `"linux"`), falling back to `CodePath`.
    pub fn code_path_for(&self, platform: &str) -> &str {
        let specific = match platform {
            "mac" => &self.code_path_mac,
            "windows" => &self.code_path_win,
            "linux" => &self.code_path_linux,
            _ => &None,
        };
        specific.as_deref().unwrap_or(&self.code_path)
    }

    /// Whether the manifest allows this platform. An empty `OS` list allows all.
    pub fn runs_on(&self, platform: &str) -> bool {
        self.os.is_empty() || self.os.iter().any(|o| o.platform == platform)
    }

    /// Whether this plugin has no actions: a headless plugin (device plugins).
    pub fn is_headless(&self) -> bool {
        self.actions.is_empty()
    }
}

