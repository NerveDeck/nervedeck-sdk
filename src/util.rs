//! Helpers that are not part of Elgato's SDK: where a plugin keeps files, text that fits a key,
//! notifications, and the OS.

use std::path::PathBuf;
use std::process::{Command, Stdio};

use crate::error::{Error, Result};

/// This plugin's own folder, which survives updates (its package folder is replaced on every one):
/// `NerveDeck/plugin-data/<uuid>` in the user's data directory. `NERVEDECK_PLUGIN_DATA` overrides
/// it. Created on first use.
pub fn data_dir() -> PathBuf {
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let dir = var("NERVEDECK_PLUGIN_DATA").unwrap_or_else(|| {
        let Ok(info) = crate::stream_deck::info() else { return PathBuf::from(".") };
        let home = || var("HOME").unwrap_or_default();
        let base = if cfg!(windows) {
            var("APPDATA").unwrap_or_default()
        } else if cfg!(target_os = "macos") {
            home().join("Library/Application Support")
        } else {
            var("XDG_DATA_HOME").unwrap_or_else(|| home().join(".local/share"))
        };
        base.join("NerveDeck").join("plugin-data").join(&info.plugin.uuid)
    });
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// `data_dir()/name`.
pub fn data_file(name: &str) -> PathBuf {
    data_dir().join(name)
}

/// Write `data_dir()/name` readable by the user only (Unix mode 0600; on Windows the per-user
/// profile folder's ACL already covers it).
pub fn write_private(name: &str, value: &str) -> Result {
    use std::io::Write;
    let path = data_file(name);
    // Recreated, not truncated: an older file may carry wider permissions.
    let _ = std::fs::remove_file(&path);
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut opts, 0o600);
    let mut f = opts.open(&path).map_err(|e| Error::msg(format!("could not save {name}: {e}")))?;
    f.write_all(value.as_bytes()).map_err(|e| Error::msg(format!("could not save {name}: {e}")))
}

/// Cut each line of `text` to `max` characters, ending a cut line with `…`. A key shows about two
/// lines of eight to ten characters, so use this on anything of unknown length.
pub fn fit(text: impl AsRef<str>, max: usize) -> String {
    text.as_ref()
        .lines()
        .map(|l| {
            let l = l.trim();
            if l.chars().count() <= max {
                l.to_string()
            } else {
                format!("{}…", l.chars().take(max.saturating_sub(1)).collect::<String>().trim_end())
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// A short system notification; logged where the OS has no simple way.
pub fn notify(title: &str, message: &str) {
    let mut cmd = if cfg!(target_os = "linux") {
        let mut c = Command::new("notify-send");
        c.args(["--", title, message]);
        c
    } else if cfg!(target_os = "macos") {
        // The text is passed as arguments, never spliced into the script.
        let mut c = Command::new("osascript");
        c.args(["-e", "on run argv", "-e", "display notification (item 2 of argv) with title (item 1 of argv)", "-e", "end run", title, message]);
        c
    } else {
        crate::stream_deck::logger().info(format!("{title}: {message}"));
        return;
    };
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    match cmd.spawn() {
        Ok(mut child) => drop(std::thread::spawn(move || child.wait())),
        Err(e) => crate::stream_deck::logger().warn(format!("{title}: {message} (no notification: {e})")),
    }
}

/// UTC, `YYYY-MM-DDTHH:MM:SS.mmmZ`.
pub(crate) fn timestamp() -> String {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let secs = since.as_secs() as i64;
    let (days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Civil date from days since 1970-01-01.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z", rest / 3600, rest / 60 % 60, rest % 60, since.subsec_millis())
}

/// Tests that point `NERVEDECK_PLUGIN_DATA` (process-wide) at their own folder hold this.
#[cfg(test)]
#[allow(dead_code)]
pub(crate) static DATA_DIR_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_line_is_cut_and_a_short_one_kept() {
        assert_eq!(fit("Display brightness 50", 10), "Display b…");
        assert_eq!(fit("CPU 42%\nUp 3 hours and more", 10), "CPU 42%\nUp 3 hour…");
        assert_eq!(fit("Done", 10), "Done");
    }
}
