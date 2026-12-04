//! The Stream Deck plugin contract, defined once for the host and every SDK.
//!
//! Source of truth: Elgato's open SDK documentation (`elgatosf/streamdeck`, MIT):
//! `docs/sdk/references/manifest.mdx`, `websocket/plugin.mdx`, `websocket/ui.mdx`. Nothing here is
//! taken from the Stream Deck application. A plugin built on these types runs in Stream Deck; a
//! Stream Deck plugin runs in a host built on these types.
//!
//! Layout:
//! - [`registration`]: the command-line parameters, the `-info` JSON and the register message.
//! - [`event`]: everything a host sends a plugin ([`event::Event`]).
//! - [`command`]: everything a plugin sends a host ([`command::Command`]).
//! - [`manifest`]: `manifest.json`.
//! - [`ext`]: NerveDeck's optional extensions. A plugin sends one only when the host announced it in
//!   the registration info ([`registration::RegistrationInfo::nervedeck`]), so Stream Deck never
//!   sees them.
//!
//! Receivers ignore unknown events, commands and fields: every enum ends in an `Unknown` catch-all.

pub mod command;
pub mod event;
pub mod ext;
pub mod manifest;
pub mod registration;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// A JSON object (settings, resources).
pub type JsonObject = Map<String, Value>;

/// What kind of control an action instance sits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Controller {
    Keypad,
    Encoder,
    Neo,
}

/// Grid position of an action instance. Absent for actions in a multi-action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Coordinates {
    pub column: u32,
    pub row: u32,
}

/// Which part of a key a `setTitle` / `setImage` addresses: 0 both, 1 hardware, 2 software.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Target(pub u8);

impl Target {
    pub const HARDWARE_AND_SOFTWARE: Target = Target(0);
    pub const HARDWARE: Target = Target(1);
    pub const SOFTWARE: Target = Target(2);
}
