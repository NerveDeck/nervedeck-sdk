//! # nervedeck-sdk
//!
//! Elgato's Stream Deck TypeScript SDK (`@elgato/streamdeck`), in Rust: the same objects, events and
//! methods, so a plugin written with it is a Stream Deck plugin. It runs in Stream Deck and in
//! NerveDeck, on Windows, macOS and (NerveDeck) Linux.
//!
//! ```no_run
//! use nervedeck_sdk::{stream_deck, KeyDownEvent, SingletonAction};
//!
//! struct Ping;
//!
//! impl SingletonAction for Ping {
//!     fn manifest_id(&self) -> &str {
//!         "com.example.demo.ping"
//!     }
//!     fn on_key_down(&self, ev: KeyDownEvent) {
//!         ev.action.show_ok();
//!     }
//! }
//!
//! fn main() -> nervedeck_sdk::Result {
//!     stream_deck::actions::register_action(Ping)?;
//!     stream_deck::connect()?;
//!     stream_deck::wait();
//!     Ok(())
//! }
//! ```
//!
//! As with Elgato's SDK, `manifest.json` and the property inspector are files you write.
//!
//! **Beyond Elgato's SDK**, and only these: [`device_plugin`] (hardware brought by a plugin, a
//! NerveDeck extension) and utilities (files, notifications, secrets, OAuth, OS information,
//! drawing).

pub mod device_plugin;
mod error;
pub mod events;
pub mod stream_deck;
mod util;
#[cfg(feature = "oauth")]
pub mod oauth;
#[cfg(feature = "secrets")]
pub mod secrets;
#[cfg(feature = "render")]
pub mod render;
#[cfg(any(feature = "os-window", feature = "os-apps", feature = "os-clipboard", feature = "os-pointer"))]
pub mod os;

pub use nervedeck_contract as contract;
pub use nervedeck_contract::registration::{RegistrationInfo, Size};
pub use nervedeck_contract::{Controller, Coordinates, JsonObject, Target};
pub use error::{Error, Result};
pub use events::*;
pub use nervedeck_protocol as protocol;
pub use serde_json::{self, json, Value};
pub use stream_deck::actions::{Action, ActionContext, DialAction, ImageOptions, KeyAction, NeoInfobarAction, Resources, SingletonAction, TitleOptions, TriggerDescriptionOptions};
pub use stream_deck::devices::{Device, DeviceType};
pub use stream_deck::{Disposable, LogLevel, Logger};
pub use util::{data_dir, data_file, fit, notify, write_private};

/// Layout feedback for dials: item keys to a value or a partial item.
pub type FeedbackPayload = JsonObject;
