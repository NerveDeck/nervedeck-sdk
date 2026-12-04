//! The `streamDeck` object of Elgato's TypeScript SDK (`@elgato/streamdeck` 3.0.7), in Rust.
//!
//! | TypeScript | Rust |
//! |---|---|
//! | `streamDeck.actions` | [`actions`] |
//! | `streamDeck.devices` | [`devices`] |
//! | `streamDeck.i18n` | [`i18n()`] |
//! | `streamDeck.info` | [`info()`] |
//! | `streamDeck.logger` | [`logger()`] |
//! | `streamDeck.profiles` | [`profiles`] |
//! | `streamDeck.settings` | [`settings`] |
//! | `streamDeck.system` | [`system`] |
//! | `streamDeck.ui` | [`ui`] |
//! | `streamDeck.connect()` | [`connect()`], then [`wait()`] |
//!
//! Differences that come from the language: calls that return a Promise block (call them from a
//! handler or your own thread); handlers for one key or dial run in order on their own thread, so a
//! slow one delays only that key; and, with no event loop to keep the process alive, `main` ends with
//! [`wait()`].

pub mod actions;
mod connection;
pub mod devices;
mod i18n;
mod logger;
mod manifest;
pub mod profiles;
pub mod settings;
pub mod system;
pub mod ui;
mod version;

pub use connection::{connect, connect_with, info, wait, Disposable};
pub use i18n::{i18n, I18nProvider};
pub use logger::{logger, LogLevel, Logger};
pub use version::Version;

pub(crate) use connection::{connection, Dispatch};
pub(crate) use manifest::{manifest, requires_version};
