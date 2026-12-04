//! What the SDK reads of the plugin's own `manifest.json` (in the working directory).

use std::sync::OnceLock;

use serde_json::Value;

use super::{connection, Version};
use crate::error::{Error, Result};

/// `None` when the file is not valid JSON; an error when there is none.
pub(crate) fn manifest() -> Result<Option<&'static Value>> {
    static MANIFEST: OnceLock<Option<Option<Value>>> = OnceLock::new();
    MANIFEST
        .get_or_init(|| std::fs::read_to_string("manifest.json").ok().map(|t| serde_json::from_str(&t).ok()))
        .as_ref()
        .map(Option::as_ref)
        .ok_or_else(|| Error::msg("Failed to read manifest.json as the file does not exist."))
}

/// Refuse `feature` when the app, or the manifest's `Software.MinimumVersion`, is older than
/// `major.minor`.
pub(crate) fn requires_version(major: u32, minor: u32, feature: &str) -> Result {
    let required = Version { major, minor, patch: 0, build: 0 };
    let running = Version::parse(&connection().params()?.info().map_err(|e| Error::msg(e.to_string()))?.application.version)?;
    if running.key() < required.key() {
        return Err(Error::msg(format!(
            "[ERR_NOT_SUPPORTED]: {feature} requires Stream Deck version {major}.{minor} or higher, but current version is {}.{}; please update Stream Deck and the \"Software.MinimumVersion\" in the plugin's manifest to \"{major}.{minor}\" or higher.",
            running.major, running.minor
        )));
    }
    let declared = manifest()?.and_then(|m| m["Software"]["MinimumVersion"].as_str()).map(Version::parse).transpose()?;
    if declared.is_some_and(|d| d.key() < required.key()) {
        return Err(Error::msg(format!(
            "[ERR_NOT_SUPPORTED]: {feature} requires Stream Deck version {major}.{minor} or higher; please update the \"Software.MinimumVersion\" in the plugin's manifest to \"{major}.{minor}\" or higher."
        )));
    }
    Ok(())
}
