//! `streamDeck.logger`: levelled, scoped lines in `logs/<plugin uuid>.0.log` inside the plugin's
//! folder (10 files of 50 MiB), and on the console in a debug build.

use std::fmt::Display;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LogLevel {
    Error,
    Warn,
    Info,
    Debug,
    Trace,
}

const MAX_FILES: usize = 10;
const MAX_SIZE: u64 = 50 * 1024 * 1024;
const DEBUG_MODE: bool = cfg!(debug_assertions);

#[derive(Clone)]
pub struct Logger {
    level: Arc<AtomicU8>,
    scope: String,
}

/// The plugin's logger.
pub fn logger() -> &'static Logger {
    static LOGGER: OnceLock<Logger> = OnceLock::new();
    LOGGER.get_or_init(|| {
        let level = if DEBUG_MODE { LogLevel::Debug } else { LogLevel::Info };
        Logger { level: Arc::new(AtomicU8::new(level as u8)), scope: String::new() }
    })
}

/// The package folder's name without `.sdPlugin`.
fn plugin_folder_name() -> String {
    let name = std::env::current_dir().ok().and_then(|d| d.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_else(|| "plugin".into());
    name.strip_suffix(".sdPlugin").unwrap_or(&name).to_string()
}

struct File {
    path: PathBuf,
    name: String,
    size: u64,
}

impl File {
    fn numbered(dir: &std::path::Path, name: &str, index: usize) -> PathBuf {
        dir.join(format!("{name}.{index}.log"))
    }

    /// Move the files up one place, dropping the oldest.
    fn rotate(dir: &std::path::Path, name: &str) {
        if std::fs::create_dir_all(dir).is_err() {
            return;
        }
        let _ = std::fs::remove_file(Self::numbered(dir, name, MAX_FILES - 1));
        for i in (0..MAX_FILES - 1).rev() {
            let _ = std::fs::rename(Self::numbered(dir, name, i), Self::numbered(dir, name, i + 1));
        }
    }

    fn write(line: &str) {
        static FILE: Mutex<Option<File>> = Mutex::new(None);
        // A unit test has no package folder to write into.
        if cfg!(test) {
            return;
        }
        let mut slot = FILE.lock().unwrap_or_else(|e| e.into_inner());
        let dir = PathBuf::from("logs");
        let file = slot.get_or_insert_with(|| {
            let name = plugin_folder_name();
            Self::rotate(&dir, &name);
            File { path: Self::numbered(&dir, &name, 0), name, size: 0 }
        });
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&file.path) {
            if writeln!(f, "{line}").is_ok() {
                file.size += line.len() as u64 + 1;
            }
        }
        if file.size >= MAX_SIZE {
            Self::rotate(&dir, &file.name);
            file.size = 0;
        }
    }
}

impl Logger {
    pub fn level(&self) -> LogLevel {
        match self.level.load(Ordering::Relaxed) {
            0 => LogLevel::Error,
            1 => LogLevel::Warn,
            2 => LogLevel::Info,
            3 => LogLevel::Debug,
            _ => LogLevel::Trace,
        }
    }

    /// `trace` is only available in a debug build; elsewhere it falls back to `info`.
    pub fn set_level(&self, level: LogLevel) -> &Self {
        let level = if !DEBUG_MODE && level == LogLevel::Trace { LogLevel::Info } else { level };
        self.level.store(level as u8, Ordering::Relaxed);
        self
    }

    /// A logger whose lines name `scope`; it follows this logger's level.
    pub fn create_scope(&self, scope: &str) -> Logger {
        let scope = scope.trim();
        let scope = match (self.scope.as_str(), scope) {
            (parent, "") => parent.to_string(),
            ("", child) => child.to_string(),
            (parent, child) => format!("{parent}->{child}"),
        };
        Logger { level: self.level.clone(), scope }
    }

    pub fn error(&self, message: impl Display) {
        self.write(LogLevel::Error, message)
    }
    pub fn warn(&self, message: impl Display) {
        self.write(LogLevel::Warn, message)
    }
    pub fn info(&self, message: impl Display) {
        self.write(LogLevel::Info, message)
    }
    pub fn debug(&self, message: impl Display) {
        self.write(LogLevel::Debug, message)
    }
    pub fn trace(&self, message: impl Display) {
        self.write(LogLevel::Trace, message)
    }

    fn write(&self, level: LogLevel, message: impl Display) {
        if level > self.level() {
            return;
        }
        let name = format!("{level:?}").to_uppercase();
        let scope = if self.scope.is_empty() { String::new() } else { format!("{}: ", self.scope) };
        let line = format!("{} {name:<5} {scope}{message}", crate::util::timestamp());
        if DEBUG_MODE {
            let _ = writeln!(std::io::stderr(), "{line}");
        }
        File::write(&line);
    }
}
