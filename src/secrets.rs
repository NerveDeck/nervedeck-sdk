//! Secrets (sign-in tokens, passwords, API keys) kept in the OS credential store (feature `secrets`,
//! also enabled by `oauth`): the macOS Keychain, the Windows Credential Manager, or the Linux Secret
//! Service (GNOME Keyring, KWallet).
//!
//! ```ignore
//! nervedeck_sdk::secrets::set("api-token", &token)?;
//! let token = nervedeck_sdk::secrets::get("api-token");
//! ```
//!
//! Where there is no store (a Linux session without a Secret Service) the plugin keeps a
//! file, readable by the user only, and logs why.

use crate::stream_deck::logger;
use crate::{data_dir, data_file, write_private, Result};
use std::collections::HashMap;
use std::sync::Mutex;

/// Values this process already read or wrote (`None` = deleted), so the store is asked once.
static CACHE: Mutex<Option<HashMap<String, Option<String>>>> = Mutex::new(None);

/// Tests keep to owner-only files, never the real store.
fn uses_store() -> bool {
    !cfg!(test)
}

fn cached(name: &str) -> Option<Option<String>> {
    CACHE.lock().unwrap_or_else(|e| e.into_inner()).as_ref()?.get(name).cloned()
}

fn remember(name: &str, value: Option<&str>) {
    CACHE.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new).insert(name.into(), value.map(String::from));
}

/// The secret saved under `name`, if any.
pub fn get(name: &str) -> Option<String> {
    let path = data_file(name);
    if let Ok(text) = std::fs::read_to_string(&path) {
        if !uses_store() {
            return Some(text).filter(|t| !t.is_empty());
        }
        // A file kept while there was no store (empty = deleted since): move it into the store.
        if text.is_empty() {
            store_delete(name);
            let _ = std::fs::remove_file(&path);
            remember(name, None);
            return None;
        }
        store_put(name, &text);
        return Some(text);
    }
    if let Some(v) = cached(name) {
        return v;
    }
    if !uses_store() {
        return None;
    }
    let v = entry(name).ok().and_then(|e| e.get_password().ok());
    remember(name, v.as_deref());
    v
}

/// Save `value` under `name` (an empty value removes it, like [`delete`]).
pub fn set(name: &str, value: &str) -> Result<()> {
    if uses_store() {
        if value.is_empty() {
            delete(name);
        } else {
            store_put(name, value);
        }
        return Ok(());
    }
    write_private(name, value)?;
    remember(name, Some(value).filter(|v| !v.is_empty()));
    Ok(())
}

/// Remove the secret saved under `name`.
pub fn delete(name: &str) {
    if uses_store() {
        store_delete(name);
        let _ = std::fs::remove_file(data_file(name));
    } else if let Err(e) = write_private(name, "") {
        // An empty file records the removal.
        logger().warn(e.message());
    }
    remember(name, None);
}

/// One credential-store item per plugin and name. The service names the plugin by its id (the data
/// folder's name), so two plugins never share an item.
fn entry(name: &str) -> keyring::Result<keyring::Entry> {
    let id = data_dir()
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.is_empty() && n != ".")
        .or_else(|| std::env::current_exe().ok()?.file_stem().map(|s| s.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "plugin".into());
    keyring::Entry::new(&format!("NerveDeck plugin {id}"), name)
}

/// Save into the store and drop the file; without a store keep the file (user-only).
fn store_put(name: &str, value: &str) {
    remember(name, Some(value));
    match entry(name).and_then(|e| e.set_password(value)) {
        Ok(()) => {
            let _ = std::fs::remove_file(data_file(name));
        }
        Err(e) => {
            logger().warn(format!("OS credential store unavailable ({e}); keeping {name} in the plugin data folder, readable by this user only"));
            if let Err(e) = write_private(name, value) {
                logger().warn(e.message());
            }
        }
    }
}

fn store_delete(name: &str) {
    if let Ok(e) = entry(name) {
        match e.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => {}
            Err(e) => logger().warn(format!("could not remove {name} from the OS credential store: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tests use files only, owner-only on Unix.
    #[test]
    fn handoff_round_trip() {
        let _guard = crate::util::DATA_DIR_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("nd-secrets-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("NERVEDECK_PLUGIN_DATA", &dir);

        set("nd-test-secret", "s3cret").unwrap();
        assert_eq!(get("nd-test-secret").as_deref(), Some("s3cret"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(dir.join("nd-test-secret")).unwrap().permissions().mode() & 0o777, 0o600);
        }
        delete("nd-test-secret");
        assert_eq!(get("nd-test-secret"), None);
        // The empty file records the removal.
        assert_eq!(std::fs::read_to_string(dir.join("nd-test-secret")).unwrap(), "");
        let _ = std::fs::remove_dir_all(dir);
    }
}

