//! `streamDeck.profiles`.

use nervedeck_contract::command::{Command, ProfilePayload};

use super::{connection, requires_version};
use crate::error::Result;

/// Switch `device` to one of the profiles in the plugin's manifest; `None` goes back to the previous
/// one. A page needs Stream Deck 6.5.
pub fn switch_to_profile(device: &str, profile: Option<&str>, page: Option<u32>) -> Result {
    if page.is_some() {
        requires_version(6, 5, "Switching to a profile page")?;
    }
    connection().send(&Command::SwitchToProfile { context: connection().plugin_context(), device: device.into(), payload: ProfilePayload { page, profile: profile.map(String::from) } });
    Ok(())
}
