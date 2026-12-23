//! Start an app the way the OS's own launcher would, never as a child of the caller.
//!
//! Spawning an app's binary from NerveDeck (or from a plugin) makes it NerveDeck's child: Task
//! Manager groups it under NerveDeck, it inherits NerveDeck's environment, job object, token and
//! working folder, macOS starts a second copy instead of bringing the running one forward and
//! credits its privacy prompts to NerveDeck, and on Linux it lands in NerveDeck's systemd scope with
//! NerveDeck's `GIO_LAUNCHED_DESKTOP_FILE`, so the desktop takes its windows for NerveDeck's. Every
//! launch here goes through the path the desktop itself uses:
//!
//! - **Windows:** an `.exe` is created with the Shell (Explorer) as its parent process
//!   (`PROC_THREAD_ATTRIBUTE_PARENT_PROCESS`), so it gets Explorer's token, job and a fresh user
//!   environment, just like a Start menu launch. Anything else (`shell:AppsFolder\…` ids, shortcuts,
//!   documents) is handed to `explorer.exe`; with arguments, to `ShellExecuteExW`.
//! - **macOS:** a bundle through LaunchServices (`open -a`), so the running copy comes forward and
//!   launchd is its parent; a plain executable detached (see below).
//! - **Linux:** a `.desktop` entry through `gio launch` (startup notification, `Terminal=`, D-Bus
//!   activation), else its `Exec` line detached. Both run in a transient `systemd-run --user --scope`
//!   of their own when the user manager runs: `gio launch` alone leaves the app in the caller's
//!   cgroup, where stopping the caller's service, or the OOM killer, takes the app down with it. The
//!   caller's launch hints and AppImage paths are taken out of the environment.

use std::path::Path;

use crate::{Error, Result};

/// Start `app` (an entry of [`crate::apps::installed`]) with `args`.
#[cfg(feature = "apps")]
pub fn app(app: &crate::apps::InstalledApp, args: &[String]) -> Result {
    launch(&app.value, args, app.working_dir.as_deref().map(Path::new))
}

/// Start `target` with `args`, detached from this process.
///
/// `target` is what [`crate::apps::InstalledApp::value`] holds (a `.exe` path or
/// `shell:AppsFolder\…` id on Windows, an `.app` bundle on macOS, a `.desktop` file on Linux), or
/// any executable, document or folder path. `working_dir` is the folder to start in; `None` leaves
/// the platform default (the executable's folder on Windows).
pub fn launch(target: &str, args: &[String], working_dir: Option<&Path>) -> Result {
    launch_with(target, args, working_dir, &[])
}

/// [`launch`], also leaving out the caller's own variables named in `env_remove` (ones the caller
/// set only for itself, such as a forced `GDK_BACKEND`). Windows gives the app a fresh user
/// environment and macOS launchd's, so it matters on Linux and for plain programs on macOS.
pub fn launch_with(target: &str, args: &[String], working_dir: Option<&Path>, env_remove: &[&str]) -> Result {
    let target = target.trim();
    if target.is_empty() {
        return Err(Error::msg("No app to open"));
    }
    // A full path that isn't there is a mistake to report, not something to hand to an opener
    // (which would start, then fail where nobody sees it).
    let path = Path::new(target);
    if !target.contains("://") && path.is_absolute() && !path.exists() {
        return Err(Error::msg(format!("{target} doesn't exist")));
    }
    sys::launch(target, args, working_dir, env_remove)
}

/// How a command started with [`run`] shows on Windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Console {
    /// Its own console window, as when typed in a new Command Prompt.
    New,
    /// No console window at all.
    Hidden,
}

/// Windows: run a console program (a shell command line, a script host) the way [`launch`] starts an
/// app: under the Shell with a fresh user environment, outside the caller's MSIX package, job and
/// process tree, plus the variables in `env` (the caller's own values for the command, such as
/// placeholders passed through `%VAR%`). `exe` without a folder is looked up on the `PATH`.
#[cfg(windows)]
pub fn run(exe: &str, args: &[String], working_dir: Option<&Path>, console: Console, env: &[(String, String)]) -> Result {
    let exe = exe.trim();
    if exe.is_empty() {
        return Err(Error::msg("No program to run"));
    }
    sys::run(exe, args, working_dir, console, env)
}

/// macOS and Linux: run `argv` the way [`launch`] starts a plain program: not our child, in its own
/// process group (on Linux also a scope of its own, see [`scoped`]), its output discarded, from
/// `working_dir` or the home folder. The program is looked up on the `PATH`; `id` names the scope.
#[cfg(unix)]
pub fn detach(argv: &[String], id: &str, working_dir: Option<&Path>, env_remove: &[&str]) -> Result {
    sys::detach(argv, id, working_dir, env_remove)
}

/// Linux: `argv` inside a transient systemd scope of its own, for a caller that has to start the
/// program itself (to read its exit status, which passes through). `argv` unchanged without a
/// systemd user manager. `id` is the app's desktop id, or any short name.
#[cfg(target_os = "linux")]
pub fn scoped(argv: Vec<String>, id: &str) -> Vec<String> {
    sys::scoped(argv, id)
}

/// The unit name of a launched app's scope, as the XDG systemd convention writes it
/// (`app-<launcher>-<app id>-<random>.scope`, the id escaped), so system monitors find the app's
/// name and icon. `id` may be a path; its file name counts.
#[cfg(any(target_os = "linux", test))]
fn scope_unit(id: &str, nonce: u128) -> String {
    let name = id.trim_end_matches('/').rsplit('/').next().unwrap_or_default();
    let mut escaped = String::new();
    for b in name.bytes() {
        // A leading dot would be a hidden file name; `-` separates the parts of the unit name.
        if b.is_ascii_alphanumeric() || b == b'_' || b == b':' || (b == b'.' && !escaped.is_empty()) {
            escaped.push(b as char);
        } else {
            escaped.push_str(&format!("\\x{b:02x}"));
        }
    }
    // A unit name holds at most 255 characters; cut between escapes.
    while escaped.len() > 180 {
        let cut = escaped.rfind("\\x").filter(|i| i + 4 == escaped.len()).unwrap_or(escaped.len() - 1);
        escaped.truncate(cut);
    }
    if escaped.is_empty() {
        escaped.push_str("app");
    }
    format!("app-nervedeck-{escaped}-{nonce}.scope")
}

/// An environment block for `CreateProcessW` (`CREATE_UNICODE_ENVIRONMENT`): `base` with `extra` set
/// on top (names compared without case, as Windows does), sorted by name, `NAME=value` strings ending
/// in an empty one.
#[cfg(any(windows, test))]
fn env_block(base: Vec<(String, String)>, extra: &[(String, String)]) -> Vec<u16> {
    let mut vars: Vec<(String, String)> = base.into_iter().filter(|(k, _)| !extra.iter().any(|(e, _)| e.eq_ignore_ascii_case(k))).collect();
    vars.extend(extra.iter().cloned());
    vars.sort_by_key(|(k, _)| k.to_uppercase());
    let mut block: Vec<u16> = Vec::new();
    for (k, v) in vars {
        block.extend(format!("{k}={v}").encode_utf16());
        block.push(0);
    }
    if block.is_empty() {
        block.push(0);
    }
    block.push(0);
    block
}

/// The `NAME=value` strings of an environment block, as pairs. Entries such as `=C:=C:\` (a drive's
/// current folder) keep their leading `=` in the name.
#[cfg(any(windows, test))]
fn env_pairs(block: &[u16]) -> Vec<(String, String)> {
    block
        .split(|c| *c == 0)
        .take_while(|s| !s.is_empty())
        .filter_map(|s| {
            let s = String::from_utf16_lossy(s);
            let at = s.char_indices().skip(1).find(|(_, c)| *c == '=')?.0;
            Some((s[..at].to_string(), s[at + 1..].to_string()))
        })
        .collect()
}

// ── Unix: detach a command line ─────────────────────────────────────────────────────────────────

/// Run `argv` so that it is not our child: `sh` starts it in the background and exits at once, so
/// the program is reparented to init (or the session's subreaper), in its own process group, with
/// no stdio from us. `prefix` goes before `argv` (a scope or terminal wrapper).
#[cfg(unix)]
fn spawn_detached(argv: &[String], working_dir: Option<&Path>, env_remove: &[String], env_set: &[(String, String)]) -> Result {
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};

    let Some(program) = argv.first() else { return Err(Error::msg("Nothing to start")) };
    if unix_which(program).is_none() {
        return Err(Error::msg(format!("{program} isn't installed")));
    }
    let mut cmd = Command::new("/bin/sh");
    // `$0` is "sh"; the program and its arguments are "$@", never parsed by the shell.
    cmd.arg("-c").arg(r#""$@" </dev/null >/dev/null 2>&1 &"#).arg("sh").args(argv);
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0);
    if let Some(dir) = working_dir.filter(|d| d.is_dir()) {
        cmd.current_dir(dir);
    } else if let Some(home) = std::env::var_os("HOME") {
        // Not NerveDeck's own folder: the program would hold it open and see it as its cwd.
        cmd.current_dir(home);
    }
    for k in env_remove {
        cmd.env_remove(k);
    }
    for (k, v) in env_set {
        cmd.env(k, v);
    }
    // `sh` exits as soon as the program is started: waiting reaps it, so no zombie is left.
    let status = cmd.status().map_err(|e| Error::msg(format!("Could not start {program}: {e}")))?;
    if !status.success() {
        return Err(Error::msg(format!("Could not start {program}")));
    }
    Ok(())
}

/// `program` itself when it holds a `/`, else the first match on `PATH`.
#[cfg(unix)]
fn unix_which(program: &str) -> Option<std::path::PathBuf> {
    if program.contains('/') {
        let p = std::path::PathBuf::from(program);
        return p.is_file().then_some(p);
    }
    std::env::var_os("PATH").and_then(|paths| std::env::split_paths(&paths).map(|d| d.join(program)).find(|p| p.is_file()))
}

/// The environment changes that keep the caller's identity and bundled libraries out of what it
/// starts: launch hints that name the caller's desktop file or startup sequence, and, when the
/// caller runs from an AppImage, its variables and every path-list entry inside the image.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn clean_env(vars: impl Iterator<Item = (String, String)>) -> (Vec<String>, Vec<(String, String)>) {
    const HINTS: &[&str] = &[
        "GIO_LAUNCHED_DESKTOP_FILE",
        "GIO_LAUNCHED_DESKTOP_FILE_PID",
        "BAMF_DESKTOP_FILE_HINT",
        "DESKTOP_STARTUP_ID",
        "XDG_ACTIVATION_TOKEN",
    ];
    const APPIMAGE: &[&str] = &["APPIMAGE", "APPDIR", "ARGV0", "OWD"];
    let vars: Vec<(String, String)> = vars.collect();
    let appdir = vars.iter().find(|(k, _)| k == "APPDIR").map(|(_, v)| v.trim_end_matches('/').to_owned()).filter(|d| !d.is_empty());
    let mut remove: Vec<String> = HINTS.iter().map(|s| s.to_string()).collect();
    let mut set = Vec::new();
    if let Some(appdir) = appdir {
        remove.extend(APPIMAGE.iter().map(|s| s.to_string()));
        let inside = |p: &str| p == appdir || p.starts_with(&format!("{appdir}/"));
        for (k, v) in &vars {
            if APPIMAGE.contains(&k.as_str()) || HINTS.contains(&k.as_str()) {
                continue;
            }
            if !v.contains(':') {
                if inside(v) {
                    remove.push(k.clone());
                }
                continue;
            }
            if v.split(':').any(inside) {
                let kept: Vec<&str> = v.split(':').filter(|p| !p.is_empty() && !inside(p)).collect();
                if kept.is_empty() {
                    remove.push(k.clone());
                } else {
                    set.push((k.clone(), kept.join(":")));
                }
            }
        }
    }
    (remove, set)
}

// ── Linux ───────────────────────────────────────────────────────────────────────────────────────

#[cfg(target_os = "linux")]
mod sys {
    use super::*;
    use crate::linux::desktop::DesktopEntry;
    use std::process::{Command, Stdio};

    pub fn launch(target: &str, args: &[String], working_dir: Option<&Path>, env_remove: &[&str]) -> Result {
        let (mut remove, set) = clean_env(std::env::vars());
        remove.extend(env_remove.iter().map(|s| s.to_string()));
        let path = Path::new(target);
        if path.extension().is_some_and(|e| e == "desktop") && path.is_file() {
            return desktop_entry(path, args, working_dir, &remove, &set);
        }
        if is_executable(path) || (!target.contains('/') && unix_which(target).is_some()) {
            let mut argv = vec![target.to_owned()];
            argv.extend(args.iter().cloned());
            return spawn_detached(&scoped(argv, target), working_dir, &remove, &set);
        }
        // A document, folder or URL: the user's default app for it.
        let opener = if unix_which("gio").is_some() { vec!["gio".to_owned(), "open".to_owned()] } else { vec!["xdg-open".to_owned()] };
        let mut argv = opener;
        argv.push(target.to_owned());
        // Scoped too: the opener starts the handler itself when it isn't running yet.
        spawn_detached(&scoped(argv, "open"), working_dir, &remove, &set)
    }

    pub fn detach(argv: &[String], id: &str, working_dir: Option<&Path>, env_remove: &[&str]) -> Result {
        // Checked here: inside a scope only `systemd-run` would see that it's missing.
        let Some(program) = argv.first() else { return Err(Error::msg("Nothing to start")) };
        if unix_which(program).is_none() {
            return Err(Error::msg(format!("{program} isn't installed")));
        }
        let (mut remove, set) = clean_env(std::env::vars());
        remove.extend(env_remove.iter().map(|s| s.to_string()));
        spawn_detached(&scoped(argv.to_vec(), id), working_dir, &remove, &set)
    }

    fn desktop_entry(path: &Path, args: &[String], working_dir: Option<&Path>, remove: &[String], set: &[(String, String)]) -> Result {
        let id = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        // GLib's launcher does what the desktop does: startup notification, `Terminal=`,
        // `DBusActivatable=`. It leaves the app in the caller's cgroup, so it runs in a scope,
        // which lives on with the app after `gio` exits.
        if working_dir.is_none() && unix_which("gio").is_some() {
            let argv = scoped(vec!["gio".into(), "launch".into(), path.to_string_lossy().into_owned()], &id);
            let mut cmd = Command::new(&argv[0]);
            // All three to null, and wait on the exit status only: `gio launch` gives its stdio to the
            // app, so a piped stderr would keep `output()` waiting until the app closes.
            cmd.args(&argv[1..]).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
            for k in remove {
                cmd.env_remove(k);
            }
            for (k, v) in set {
                cmd.env(k, v);
            }
            if cmd.status().is_ok_and(|s| s.success()) {
                return Ok(());
            }
            // An old GLib without `gio launch`, or a launch it refused: start the Exec line.
        }
        let entry = DesktopEntry::parse(path).ok_or_else(|| Error::msg("This app's desktop entry can't be read"))?;
        let mut argv = entry.argv(args);
        if argv.is_empty() {
            return Err(Error::msg("This app's desktop entry has no command"));
        }
        if entry.terminal {
            let term = ["x-terminal-emulator", "kgx", "gnome-terminal", "konsole", "xfce4-terminal", "alacritty", "kitty", "foot", "xterm"]
                .into_iter()
                .find(|t| unix_which(t).is_some())
                .ok_or_else(|| Error::msg("This app runs in a terminal, and no terminal was found"))?;
            let mut wrapped = vec![term.to_owned(), "-e".to_owned()];
            wrapped.append(&mut argv);
            argv = wrapped;
        }
        let dir = working_dir.map(Path::to_path_buf).or_else(|| entry.working_dir.as_ref().map(Into::into));
        let mut set = set.to_vec();
        // What GLib would set: lets the app and the desktop match its windows to this entry.
        set.push(("GIO_LAUNCHED_DESKTOP_FILE".into(), path.to_string_lossy().into_owned()));
        spawn_detached(&scoped(argv, &id), dir.as_deref(), remove, &set)
    }

    /// See [`super::scoped`].
    pub fn scoped(argv: Vec<String>, id: &str) -> Vec<String> {
        let user_bus = std::env::var_os("XDG_RUNTIME_DIR").is_some_and(|d| Path::new(&d).join("bus").exists());
        if !user_bus || !Path::new("/run/systemd/system").is_dir() || unix_which("systemd-run").is_none() {
            return argv;
        }
        let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or_default();
        let mut out = vec![
            "systemd-run".to_owned(),
            "--user".into(),
            "--scope".into(),
            "--quiet".into(),
            "--collect".into(),
            format!("--unit={}", scope_unit(id, nonce % 1_000_000_000)),
            "--".into(),
        ];
        out.extend(argv);
        out
    }

    fn is_executable(p: &Path) -> bool {
        use std::os::unix::fs::PermissionsExt;
        p.is_file() && p.metadata().is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
    }
}

// ── macOS ───────────────────────────────────────────────────────────────────────────────────────

#[cfg(target_os = "macos")]
mod sys {
    use super::*;
    use std::process::{Command, Stdio};

    pub fn launch(target: &str, args: &[String], working_dir: Option<&Path>, env_remove: &[&str]) -> Result {
        let path = Path::new(target);
        let bundle = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("app")) && path.is_dir();
        if bundle || !path.exists() || !is_plain_executable(path) {
            // LaunchServices: launchd starts it (or the running copy comes forward), with the
            // user's environment, never ours. `open` itself returns as soon as it is done.
            let mut cmd = Command::new("/usr/bin/open");
            if bundle {
                cmd.arg("-a");
            }
            cmd.arg(target);
            if !args.is_empty() {
                cmd.arg("--args").args(args);
            }
            let out = cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()).output()?;
            if !out.status.success() {
                let msg = String::from_utf8_lossy(&out.stderr);
                return Err(Error::msg(format!("Could not open {target}: {}", msg.trim())));
            }
            return Ok(());
        }
        // A command-line program: detached, so it is launchd's child, not ours.
        let mut argv = vec![target.to_owned()];
        argv.extend(args.iter().cloned());
        let remove: Vec<String> = env_remove.iter().map(|s| s.to_string()).collect();
        spawn_detached(&argv, working_dir, &remove, &[])
    }

    pub fn detach(argv: &[String], _id: &str, working_dir: Option<&Path>, env_remove: &[&str]) -> Result {
        let remove: Vec<String> = env_remove.iter().map(|s| s.to_string()).collect();
        spawn_detached(argv, working_dir, &remove, &[])
    }

    fn is_plain_executable(p: &Path) -> bool {
        use std::os::unix::fs::PermissionsExt;
        p.is_file() && p.metadata().is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
    }
}

// ── Windows ─────────────────────────────────────────────────────────────────────────────────────

/// One argument quoted for a Windows command line, as `CommandLineToArgvW` and the C runtime read
/// it back.
#[cfg(any(windows, test))]
fn push_quoted(cmd: &mut String, arg: &str) {
    if !cmd.is_empty() {
        cmd.push(' ');
    }
    if !arg.is_empty() && !arg.contains([' ', '\t', '\n', '\x0b', '"']) {
        cmd.push_str(arg);
        return;
    }
    cmd.push('"');
    let mut backslashes = 0usize;
    for c in arg.chars() {
        match c {
            '\\' => backslashes += 1,
            '"' => {
                cmd.extend(std::iter::repeat_n('\\', backslashes * 2 + 1));
                cmd.push('"');
                backslashes = 0;
            }
            c => {
                cmd.extend(std::iter::repeat_n('\\', backslashes));
                cmd.push(c);
                backslashes = 0;
            }
        }
    }
    cmd.extend(std::iter::repeat_n('\\', backslashes * 2));
    cmd.push('"');
}

#[cfg(windows)]
mod sys {
    use super::*;
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::Security::{TOKEN_DUPLICATE, TOKEN_QUERY};
    use windows_sys::Win32::System::Environment::{CreateEnvironmentBlock, DestroyEnvironmentBlock};
    use windows_sys::Win32::System::Threading::{
        CreateProcessW, DeleteProcThreadAttributeList, InitializeProcThreadAttributeList, OpenProcess, OpenProcessToken,
        UpdateProcThreadAttribute, CREATE_DEFAULT_ERROR_MODE, CREATE_NEW_CONSOLE, CREATE_NEW_PROCESS_GROUP, CREATE_NO_WINDOW,
        CREATE_UNICODE_ENVIRONMENT,
        EXTENDED_STARTUPINFO_PRESENT, LPPROC_THREAD_ATTRIBUTE_LIST, PROCESS_CREATE_PROCESS, PROCESS_INFORMATION,
        PROCESS_QUERY_LIMITED_INFORMATION, PROC_THREAD_ATTRIBUTE_PARENT_PROCESS, STARTUPINFOEXW,
    };
    use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetShellWindow, GetWindowThreadProcessId, SW_SHOWNORMAL};

    pub fn launch(target: &str, args: &[String], working_dir: Option<&Path>, _env_remove: &[&str]) -> Result {
        let target = target.strip_prefix(r"\\?\").unwrap_or(target);
        let path = Path::new(target);
        if path.is_file() && path.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) {
            let dir = working_dir.map(Path::to_path_buf).or_else(|| path.parent().map(Path::to_path_buf));
            let mut cmd = String::new();
            push_quoted(&mut cmd, target);
            for a in args {
                push_quoted(&mut cmd, a);
            }
            return create_process(path, cmd, dir.as_deref());
        }
        if args.is_empty() {
            // `shell:AppsFolder\…` ids, shortcuts, documents, folders: the Shell opens them as a
            // Start menu click would. The `explorer.exe` started here hands off and exits.
            let root = std::env::var_os("SystemRoot").map(std::path::PathBuf::from).unwrap_or_else(|| r"C:\Windows".into());
            let explorer = root.join("explorer.exe");
            let mut cmd = String::new();
            push_quoted(&mut cmd, &explorer.to_string_lossy());
            push_quoted(&mut cmd, target);
            return create_process(&explorer, cmd, working_dir);
        }
        shell_execute(target, args, working_dir)
    }

    fn wide(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
        s.as_ref().encode_wide().chain(std::iter::once(0)).collect()
    }

    struct Handle(HANDLE);
    impl Drop for Handle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { CloseHandle(self.0) };
            }
        }
    }

    struct EnvBlock(*mut c_void);
    impl Drop for EnvBlock {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { DestroyEnvironmentBlock(self.0) };
            }
        }
    }

    /// The UTF-16 units of an environment block, up to and including its closing empty string.
    ///
    /// # Safety
    /// `p` points at a block made by `CreateEnvironmentBlock`, alive while the slice is used.
    unsafe fn block_slice<'a>(p: *const u16) -> &'a [u16] {
        let mut n = 0usize;
        while !(*p.add(n) == 0 && (n == 0 || *p.add(n - 1) == 0)) {
            n += 1;
        }
        std::slice::from_raw_parts(p, n + 1)
    }

    /// The Shell's process (Explorer, the desktop's owner), opened to be a parent.
    fn shell_process() -> Option<Handle> {
        unsafe {
            let hwnd = GetShellWindow();
            if hwnd.is_null() {
                return None;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == 0 {
                return None;
            }
            let h = OpenProcess(PROCESS_CREATE_PROCESS | PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            (!h.is_null()).then_some(Handle(h))
        }
    }

    /// A fresh environment for the user the Shell runs as, as Explorer gives the apps it starts.
    fn user_environment(shell: &Handle) -> Option<EnvBlock> {
        unsafe {
            let mut token: HANDLE = null_mut();
            if OpenProcessToken(shell.0, TOKEN_QUERY | TOKEN_DUPLICATE, &mut token) == 0 {
                return None;
            }
            let token = Handle(token);
            let mut env: *mut c_void = null_mut();
            (CreateEnvironmentBlock(&mut env, token.0, 0) != 0).then_some(EnvBlock(env))
        }
    }

    fn create_process(exe: &Path, cmd: String, dir: Option<&Path>) -> Result {
        create_under_shell(exe, &cmd, dir, CREATE_NEW_PROCESS_GROUP | CREATE_DEFAULT_ERROR_MODE, &[])
    }

    pub fn run(exe: &str, args: &[String], dir: Option<&Path>, console: Console, env: &[(String, String)]) -> Result {
        let mut cmd = String::new();
        push_quoted(&mut cmd, exe);
        for a in args {
            push_quoted(&mut cmd, a);
        }
        // No new process group: Ctrl+C still stops a command in its own console.
        let shows = match console {
            Console::New => CREATE_NEW_CONSOLE,
            Console::Hidden => CREATE_NO_WINDOW,
        };
        create_under_shell(Path::new(exe), &cmd, dir, shows | CREATE_DEFAULT_ERROR_MODE, env)
    }

    fn create_under_shell(exe: &Path, cmd: &str, dir: Option<&Path>, flags: u32, env: &[(String, String)]) -> Result {
        let shell = shell_process();
        match shell.as_ref().map(|s| create_with_parent(exe, cmd, dir, Some(s), flags, env)) {
            Some(Ok(())) => Ok(()),
            // No Shell (another shell, Explorer restarting) or it refused: start it ourselves,
            // still without our handles, console or error mode.
            _ => create_with_parent(exe, cmd, dir, None, flags, env),
        }
    }

    /// `env`: set on top of the environment the process gets (the Shell user's fresh one, else ours).
    fn create_with_parent(exe: &Path, cmd: &str, dir: Option<&Path>, parent: Option<&Handle>, flags: u32, env: &[(String, String)]) -> Result {
        unsafe {
            // A bare name (`cmd.exe`) is found on the PATH through the command line.
            let app = exe.is_absolute().then(|| wide(exe));
            let mut cmdline = wide(cmd);
            let dir_w = dir.filter(|d| d.is_dir()).map(wide);
            let mut si: STARTUPINFOEXW = std::mem::zeroed();
            si.StartupInfo.cb = std::mem::size_of::<STARTUPINFOEXW>() as u32;
            let mut flags = flags | CREATE_UNICODE_ENVIRONMENT;

            // Must outlive CreateProcessW: the attribute list points at them.
            let parent_handle: HANDLE = parent.map(|p| p.0).unwrap_or(null_mut());
            let mut list_buf: Vec<usize> = Vec::new();
            let mut list: LPPROC_THREAD_ATTRIBUTE_LIST = null_mut();
            let user_env = parent.and_then(user_environment);
            // With variables to add, the block is rebuilt: the user's fresh one (or ours) plus `env`.
            let merged = (!env.is_empty()).then(|| {
                let base = match &user_env {
                    Some(b) => env_pairs(block_slice(b.0 as *const u16)),
                    None => std::env::vars().collect(),
                };
                env_block(base, env)
            });
            if parent.is_some() {
                let mut size = 0usize;
                InitializeProcThreadAttributeList(null_mut(), 1, 0, &mut size);
                list_buf.resize(size.div_ceil(std::mem::size_of::<usize>()).max(1), 0);
                let l = list_buf.as_mut_ptr() as LPPROC_THREAD_ATTRIBUTE_LIST;
                if InitializeProcThreadAttributeList(l, 1, 0, &mut size) == 0 {
                    return Err(Error::msg("Could not prepare the launch"));
                }
                list = l;
                if UpdateProcThreadAttribute(
                    list,
                    0,
                    PROC_THREAD_ATTRIBUTE_PARENT_PROCESS as usize,
                    &parent_handle as *const HANDLE as *const c_void,
                    std::mem::size_of::<HANDLE>(),
                    null_mut(),
                    null(),
                ) == 0
                {
                    DeleteProcThreadAttributeList(list);
                    return Err(Error::msg("Could not prepare the launch"));
                }
                si.lpAttributeList = list;
                flags |= EXTENDED_STARTUPINFO_PRESENT;
            }
            let mut pi: PROCESS_INFORMATION = std::mem::zeroed();
            let env_ptr = match (&merged, &user_env) {
                (Some(m), _) => m.as_ptr() as *const c_void,
                (None, Some(u)) => u.0 as *const c_void,
                (None, None) => null(),
            };
            let ok = CreateProcessW(
                app.as_ref().map(|a| a.as_ptr()).unwrap_or(null()),
                cmdline.as_mut_ptr(),
                null(),
                null(),
                0, // inherit no handles
                flags,
                env_ptr,
                dir_w.as_ref().map(|d| d.as_ptr()).unwrap_or(null()),
                &si.StartupInfo,
                &mut pi,
            );
            let err = std::io::Error::last_os_error();
            if !list.is_null() {
                DeleteProcThreadAttributeList(list);
            }
            if ok == 0 {
                return Err(Error::msg(format!("Could not start {}: {err}", exe.display())));
            }
            CloseHandle(pi.hThread);
            CloseHandle(pi.hProcess);
            Ok(())
        }
    }

    /// The Shell's own launch, for a non-`.exe` target with arguments (it has to run in our process).
    fn shell_execute(target: &str, args: &[String], dir: Option<&Path>) -> Result {
        let mut params = String::new();
        for a in args {
            push_quoted(&mut params, a);
        }
        let file = wide(target);
        let params = wide(&params);
        let verb = wide("open");
        let dir_w = dir.filter(|d| d.is_dir()).map(wide);
        unsafe {
            let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
            info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
            info.fMask = SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
            info.lpVerb = verb.as_ptr();
            info.lpFile = file.as_ptr();
            info.lpParameters = params.as_ptr();
            info.lpDirectory = dir_w.as_ref().map(|d| d.as_ptr()).unwrap_or(null());
            info.nShow = SW_SHOWNORMAL;
            if ShellExecuteExW(&mut info) == 0 {
                let err = std::io::Error::last_os_error();
                return Err(Error::msg(format!("Could not open {target}: {err}")));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_arguments_quote_as_the_crt_reads_them() {
        let q = |args: &[&str]| {
            let mut s = String::new();
            for a in args {
                push_quoted(&mut s, a);
            }
            s
        };
        assert_eq!(q(&[r"C:\Program Files\App\app.exe", "--flag"]), r#""C:\Program Files\App\app.exe" --flag"#);
        assert_eq!(q(&["", "a b"]), r#""" "a b""#);
        assert_eq!(q(&[r#"say "hi""#]), r#""say \"hi\"""#);
        assert_eq!(q(&[r"C:\dir with space\"]), r#""C:\dir with space\\""#);
        assert_eq!(q(&[r"a\\b"]), r"a\\b");
    }

    #[test]
    fn launch_hints_always_go_and_appimage_paths_only_from_an_appimage() {
        let env = |pairs: &[(&str, &str)]| pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<Vec<_>>();
        let (remove, set) = clean_env(env(&[("GIO_LAUNCHED_DESKTOP_FILE", "/usr/share/applications/nervedeck.desktop"), ("PATH", "/usr/bin")]).into_iter());
        assert!(remove.contains(&"GIO_LAUNCHED_DESKTOP_FILE".to_string()));
        assert!(!remove.contains(&"PATH".to_string()) && set.is_empty());

        let (remove, set) = clean_env(
            env(&[
                ("APPDIR", "/tmp/.mount_Nerve/"),
                ("APPIMAGE", "/home/u/NerveDeck.AppImage"),
                ("LD_LIBRARY_PATH", "/tmp/.mount_Nerve/usr/lib"),
                ("XDG_DATA_DIRS", "/tmp/.mount_Nerve/usr/share:/usr/local/share:/usr/share"),
                ("GTK_PATH", "/tmp/.mount_Nerve/usr/lib/gtk-3.0"),
                ("HOME", "/home/u"),
            ])
            .into_iter(),
        );
        for k in ["APPDIR", "APPIMAGE", "LD_LIBRARY_PATH", "GTK_PATH"] {
            assert!(remove.contains(&k.to_string()), "{k}");
        }
        assert!(!remove.contains(&"HOME".to_string()));
        assert_eq!(set, [("XDG_DATA_DIRS".to_string(), "/usr/local/share:/usr/share".to_string())]);
    }

    #[test]
    fn environment_blocks_add_variables_over_the_base_without_case() {
        let base = vec![("Path".to_string(), r"C:\Windows".to_string()), ("=C:".to_string(), r"C:\".to_string()), ("TEMP".to_string(), "t".to_string())];
        let extra = [("PATH".to_string(), "mine".to_string()), ("ND_TITLE".to_string(), "a = b".to_string())];
        let block = env_block(base, &extra);
        assert_eq!(&block[block.len() - 2..], &[0, 0], "ends with an empty string");
        let pairs = env_pairs(&block);
        assert_eq!(
            pairs,
            [("=C:".into(), r"C:\".into()), ("ND_TITLE".into(), "a = b".into()), ("PATH".into(), "mine".into()), ("TEMP".into(), "t".into())]
                .map(|(k, v): (String, String)| (k, v))
        );
        assert_eq!(env_pairs(&env_block(vec![], &[])), vec![]);
    }

    #[test]
    fn a_missing_full_path_is_an_error() {
        let missing = if cfg!(windows) { r"C:\no\such\app_nervedeck_test.exe" } else { "/no/such/app_nervedeck_test" };
        assert!(launch(missing, &[], None).is_err());
    }

    /// `gio launch` must return once the app is started, not when the app exits.
    #[cfg(target_os = "linux")]
    #[test]
    fn launching_a_desktop_entry_does_not_wait_for_the_app() {
        if unix_which("gio").is_none() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("nervedeck-launch-gio-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let entry = dir.join("probe.desktop");
        std::fs::write(&entry, "[Desktop Entry]\nType=Application\nName=Probe\nExec=sleep 5\n").unwrap();
        let started = std::time::Instant::now();
        let _ = launch(&entry.to_string_lossy(), &[], None);
        let took = started.elapsed();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(took < std::time::Duration::from_secs(3), "launch waited {took:?} for the app");
    }

    #[test]
    fn scope_names_follow_the_xdg_convention() {
        assert_eq!(scope_unit("org.kde.dolphin", 7), "app-nervedeck-org.kde.dolphin-7.scope");
        assert_eq!(scope_unit("google-chrome", 7), "app-nervedeck-google\\x2dchrome-7.scope");
        assert_eq!(scope_unit("/usr/bin/My App", 7), "app-nervedeck-My\\x20App-7.scope");
        assert_eq!(scope_unit("", 7), "app-nervedeck-app-7.scope");
        let long = scope_unit(&"-".repeat(300), 7);
        assert!(long.len() < 255 && long.ends_with("\\x2d-7.scope"), "{long}");
    }

    /// Whatever way an app is started, it is in a cgroup of its own: in ours, stopping our service
    /// would stop the app too.
    #[cfg(target_os = "linux")]
    #[test]
    fn launched_apps_get_a_cgroup_of_their_own() {
        if sys::scoped(vec!["true".into()], "probe").len() == 1 {
            return; // no systemd user manager here (CI)
        }
        let ours = std::fs::read_to_string("/proc/self/cgroup").unwrap();
        let dir = std::env::temp_dir().join(format!("nervedeck-launch-cgroup-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let script = dir.join("probe.sh");
        std::fs::write(&script, "#!/bin/sh\ncat /proc/self/cgroup > \"$1.tmp\" && mv \"$1.tmp\" \"$1\"\n").unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let script = script.to_string_lossy().into_owned();
        let out = |name: &str| dir.join(name).to_string_lossy().into_owned();
        let entry = dir.join("probe-app.desktop");
        std::fs::write(&entry, format!("[Desktop Entry]\nType=Application\nName=Probe\nExec={script} {}\n", out("entry"))).unwrap();

        launch(&entry.to_string_lossy(), &[], None).unwrap();
        launch(&script, &[out("program")], None).unwrap();
        detach(&[script.clone(), out("detached")], "probe", None, &[]).unwrap();
        let read = |name: &str| {
            for _ in 0..150 {
                if let Ok(s) = std::fs::read_to_string(dir.join(name)) {
                    return s;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            panic!("{name}: the program did not run");
        };
        let got: Vec<(&str, String)> = ["entry", "program", "detached"].into_iter().map(|n| (n, read(n))).collect();
        let _ = std::fs::remove_dir_all(&dir);
        for (name, cgroup) in got {
            assert_ne!(cgroup, ours, "{name} stayed in our cgroup");
            assert!(cgroup.contains("app-nervedeck-"), "{name}: {cgroup}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn detaching_a_program_that_is_not_there_is_an_error() {
        assert!(detach(&["no-such-program-nervedeck".into()], "x", None, &[]).is_err());
        assert!(detach(&[], "x", None, &[]).is_err());
    }

    /// A launched program is reparented away from us at once.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_launched_program_is_not_our_child() {
        let dir = std::env::temp_dir().join(format!("nervedeck-launch-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let out = dir.join("ppid");
        let script = dir.join("probe.sh");
        std::fs::write(&script, format!("#!/bin/sh\nawk '{{print $4}}' /proc/$$/stat > {}.tmp && mv {0}.tmp {0}\n", out.display())).unwrap();
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        spawn_detached(&[script.to_string_lossy().into_owned()], None, &[], &[]).unwrap();
        let mut ppid = String::new();
        for _ in 0..100 {
            if let Ok(s) = std::fs::read_to_string(&out) {
                ppid = s.trim().to_owned();
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let _ = std::fs::remove_dir_all(&dir);
        assert!(!ppid.is_empty(), "the program did not run");
        assert_ne!(ppid, std::process::id().to_string());
    }
}
