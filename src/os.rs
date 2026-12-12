//! OS context, read in the plugin's own process when an action needs it, from the
//! [`nervedeck-os`](https://github.com/NerveDeck/nervedeck-sdk/tree/master/nervedeck-os) crate
//! NerveDeck itself uses. Nothing is synced or pushed to plugins; each part is a Cargo feature:
//!
//! - `os-window`: [`window`]: `target()` (the window an action should act on: the frontmost one
//!   that isn't NerveDeck's), `foreground()`, `list()`, `focus(id)`, `focus_app(app, hint)`,
//!   `watch(cb)`. NerveDeck's windows are excluded automatically.
//! - `os-apps`: [`apps`]: the installed apps, scanned once and kept; [`launch`]: start one (or any
//!   program, document or folder) as the desktop would, never as the plugin's child process.
//! - `os-focus`: [`focus`]: the target app's focused element (role, editable, password).
//! - `os-selection`: [`selection`]: the target app's selected text (`text()`, and the opt-in
//!   `text_via_copy()` for apps that don't expose it).
//! - `os-clipboard`: [`clipboard`]: the clipboard's kinds, text, files and image, read only.
//! - `os-files`: [`files`]: the files selected in File Explorer / Finder / Dolphin
//!   (`selected()`), and the folder that window shows (`current_folder()`).
//! - `os-document`: [`document`]: the file the target window has open (`path()`, macOS).
//! - `os-browser`: [`browser`]: the target browser's current tab (`tab()`: url, title).
//! - `os-pointer`: [`pointer`]: `position()` and `element_at()` (role, name, pid).
//!
//! On Linux, `linux` also gives the KWin / GNOME bridges and XDG desktop entries.

pub use nervedeck_os::{Error, Result};

#[cfg(feature = "os-window")]
pub use nervedeck_os::window;

#[cfg(feature = "os-apps")]
pub use nervedeck_os::launch;

#[cfg(feature = "os-focus")]
pub use nervedeck_os::focus;

#[cfg(feature = "os-selection")]
pub use nervedeck_os::selection;

#[cfg(feature = "os-clipboard")]
pub use nervedeck_os::clipboard;

#[cfg(feature = "os-files")]
pub use nervedeck_os::files;

#[cfg(feature = "os-document")]
pub use nervedeck_os::document;

#[cfg(feature = "os-browser")]
pub use nervedeck_os::browser;

#[cfg(feature = "os-pointer")]
pub use nervedeck_os::pointer;

#[cfg(feature = "placeholders")]
pub use nervedeck_os::{input_box, placeholders};

#[cfg(target_os = "linux")]
pub use nervedeck_os::linux;

#[cfg(target_os = "macos")]
pub use nervedeck_os::macos;

/// Installed apps, scanned once per process (the scan can take a second: Windows asks the Shell
/// through PowerShell).
#[cfg(feature = "os-apps")]
pub mod apps {
    pub use nervedeck_os::apps::InstalledApp;
    use std::sync::Mutex;

    static CACHE: Mutex<Option<Vec<InstalledApp>>> = Mutex::new(None);

    /// The installed apps, from the cache once scanned.
    pub fn installed() -> Vec<InstalledApp> {
        if let Some(list) = CACHE.lock().unwrap().as_ref() {
            return list.clone();
        }
        rescan()
    }

    /// Scan again and keep the result.
    pub fn rescan() -> Vec<InstalledApp> {
        let list = nervedeck_os::apps::installed();
        *CACHE.lock().unwrap() = Some(list.clone());
        list
    }
}

/// `text` with its `{selection}`, `{clipboard}`, `{app}`… placeholders filled from the OS now, each
/// read only if the text names it (feature `placeholders`). `{input}` asks the user.
#[cfg(feature = "placeholders")]
pub fn expand(text: &str, escape: placeholders::Escape) -> Result<String> {
    placeholders::expand(text, escape, placeholder)
}

/// What one placeholder stands for now, for [`placeholders::expand_mapped`].
#[cfg(feature = "placeholders")]
pub fn placeholder(name: placeholders::Name) -> Result<String> {
    use placeholders::Name;
    let paths = |p: Vec<std::path::PathBuf>| p.iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>().join("\n");
    Ok(match name {
        Name::Selection => selection::text()?.unwrap_or_default(),
        Name::Files | Name::File => paths(files::selected()?),
        Name::Clipboard => clipboard::text()?.unwrap_or_default(),
        Name::App => window::target().map(|w| w.app_name.unwrap_or(w.app_id)).unwrap_or_default(),
        Name::Title => window::target().and_then(|w| w.title).unwrap_or_default(),
        Name::Url => browser::tab()?.url.unwrap_or_default(),
        Name::Document => document::path()?.map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
        Name::Date | Name::Time | Name::Input => String::new(), // filled in by the parser
    })
}
