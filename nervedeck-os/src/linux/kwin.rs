//! KDE Plasma: run a bridge command as a one-shot KWin script.
//!
//! KWin's scripting API (`workspace`, `Window`) is the only interface that sees and moves every
//! window on Plasma Wayland. The script is loaded over `org.kde.kwin.Scripting`, run once, and
//! hands its result back by calling `Reply` on an object this process serves on the session bus
//! (KWin scripts can call D-Bus but not return values to the loader). Then it is unloaded.
//! [`watch`] keeps a second script loaded that reports window changes the same way.
//!
//! KWin puts a script at `/Scripting/Script<number of loaded scripts>`, a place that may be taken: by one
//! loaded at the same moment, or by one that stayed while an earlier one was unloaded. A script whose place
//! is taken can't be started, and starting the one that is there answers nothing. So one script is loaded at
//! a time ([`turn`]), and never at a place that is taken ([`load`]).

use super::bus;
use crate::{Error, Result};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};
use zbus::blocking::Connection;

const LIB: &str = include_str!("kwin.js");
const PATH: &str = "/dev/nervedeck/KWinBridge";
const IFACE: &str = "dev.nervedeck.KWinBridge";
const TIMEOUT: Duration = Duration::from_secs(3);

/// Replies by token: (JSON value, error text).
static REPLIES: Mutex<Option<HashMap<String, (String, String)>>> = Mutex::new(None);
static ARRIVED: Condvar = Condvar::new();
static SEQ: AtomicU64 = AtomicU64::new(0);

struct Bridge;

#[zbus::interface(name = "dev.nervedeck.KWinBridge")]
impl Bridge {
    fn reply(&self, token: String, value: String, error: String) {
        REPLIES.lock().unwrap().get_or_insert_with(HashMap::new).insert(token, (value, error));
        ARRIVED.notify_all();
    }
}

fn serve(conn: &Connection) -> Result {
    static SERVED: OnceLock<std::result::Result<(), String>> = OnceLock::new();
    SERVED
        .get_or_init(|| conn.object_server().at(PATH, Bridge).map(|_| ()).map_err(|e| e.to_string()))
        .clone()
        .map_err(|e| Error::msg(format!("Could not register with D-Bus: {e}")))
}

fn script_dir() -> std::path::PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR").map(Into::into).filter(|p: &std::path::PathBuf| p.is_dir()).unwrap_or_else(std::env::temp_dir)
}

/// The JS that `kwin.js` runs with: the command, its arguments and the reply callback.
fn script(cmd: &str, args: &Value, token: &str, service: &str) -> String {
    format!(
        "const CMD = {cmd}; const ARGS = {args}; const TOKEN = {token};\n\
         function reply(v, e) {{ callDBus({service}, {path}, {iface}, \"Reply\", TOKEN, JSON.stringify(v === undefined ? null : v), e); }}\n{LIB}",
        cmd = json!(cmd),
        token = json!(token),
        service = json!(service),
        path = json!(PATH),
        iface = json!(IFACE),
    )
}

pub fn call(cmd: &str, args: &Value) -> Result<Value> {
    let conn = bus::session()?;
    serve(&conn)?;
    let service = conn.unique_name().ok_or_else(|| Error::msg("D-Bus: no unique name"))?.to_string();
    let token = format!("{}-{}", std::process::id(), SEQ.fetch_add(1, Ordering::Relaxed));
    let plugin = format!("nervedeck-{token}");
    let file = script_dir().join(format!("{plugin}.js"));
    std::fs::write(&file, script(cmd, args, &token, &service))?;
    let turn = turn();
    let result = run(&conn, &file, &plugin, &token);
    unload(&conn, &plugin);
    drop(turn);
    let _ = std::fs::remove_file(&file);
    result
}

/// Waits until no other thread or process of NerveDeck's (the app, its plugins) loads a script. Dropping
/// it, or the end of the process, lets the next one go on. `None` when there can be no lock file, or when
/// another process hangs and keeps it: then the script is loaded without a turn.
fn turn() -> Option<std::fs::File> {
    turn_at(&script_dir().join("nervedeck-kwin.lock"), TIMEOUT)
}

fn turn_at(path: &std::path::Path, wait: Duration) -> Option<std::fs::File> {
    let file = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(path).ok()?;
    let deadline = Instant::now() + wait;
    loop {
        match file.try_lock() {
            Ok(()) => return Some(file),
            Err(std::fs::TryLockError::WouldBlock) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(1)),
            Err(_) => return None,
        }
    }
}

/// The numbers of the places under `/Scripting` where a script is, from what D-Bus says of that object.
fn taken(introspection: &str) -> Vec<i32> {
    introspection.split("<node name=\"Script").skip(1).filter_map(|s| s.split('"').next()?.parse().ok()).collect()
}

/// Load and start a script file under the name `plugin`. The caller has its [`turn`].
fn load(conn: &Connection, file: &std::path::Path, plugin: &str) -> Result {
    let there = bus::call::<_, String>(conn, "org.kde.KWin", "/Scripting", "org.freedesktop.DBus.Introspectable", "Introspect", &()).unwrap_or_default();
    let there = taken(&there);
    let path = file.to_string_lossy();
    let add = |name: &str| -> Result<i32> {
        let id = bus::call(conn, "org.kde.KWin", "/Scripting", "org.kde.kwin.Scripting", "loadScript", &(path.as_ref(), name))
            .map_err(|e| Error::msg(format!("KWin scripting is not available: {e}")))?;
        if id < 0 {
            return Err(Error::msg("KWin refused to load the window script"));
        }
        Ok(id)
    };
    // Each script that is loaded, started or not, moves the next one a place further.
    let mut fillers = Vec::new();
    let mut id = add(plugin);
    while id.as_ref().is_ok_and(|id| there.contains(id)) && fillers.len() < there.len() {
        unload(conn, plugin);
        let filler = format!("{plugin}-{}", fillers.len());
        id = add(&filler).and_then(|_| add(plugin));
        fillers.push(filler);
    }
    let started = id.and_then(|id| start(conn, id));
    for f in fillers {
        unload(conn, &f);
    }
    started
}

fn start(conn: &Connection, id: i32) -> Result {
    // Plasma 6 puts scripts at /Scripting/Script<id>; Plasma 5 used /<id>.
    if bus::call0(conn, "org.kde.KWin", &format!("/Scripting/Script{id}"), "org.kde.kwin.Script", "run", &()).is_err() {
        bus::call0(conn, "org.kde.KWin", &format!("/{id}"), "org.kde.kwin.Script", "run", &())?;
    }
    Ok(())
}

fn unload(conn: &Connection, plugin: &str) {
    let _ = bus::call::<_, bool>(conn, "org.kde.KWin", "/Scripting", "org.kde.kwin.Scripting", "unloadScript", &(plugin,));
}

fn run(conn: &Connection, file: &std::path::Path, plugin: &str, token: &str) -> Result<Value> {
    load(conn, file, plugin)?;
    let deadline = Instant::now() + TIMEOUT;
    let mut replies = REPLIES.lock().unwrap();
    loop {
        if let Some((value, error)) = replies.get_or_insert_with(HashMap::new).remove(token) {
            if !error.is_empty() {
                return Err(Error::msg(error));
            }
            return Ok(serde_json::from_str(&value).unwrap_or(Value::Null));
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(Error::msg("KWin did not answer"));
        }
        replies = ARRIVED.wait_timeout(replies, left).unwrap().0;
    }
}

// ── Watch ───────────────────────────────────────────────────────────────────

const WATCH_JS: &str = include_str!("kwin_watch.js");
const WATCH_IFACE: &str = "dev.nervedeck.KWinWatch";

/// Live watchers by id: the KWin script of each calls `Changed` on its own object.
static WATCHERS: Mutex<Option<HashMap<u64, Sender<()>>>> = Mutex::new(None);

struct WatchObject(u64);

#[zbus::interface(name = "dev.nervedeck.KWinWatch")]
impl WatchObject {
    fn changed(&self) {
        if let Some(tx) = WATCHERS.lock().unwrap().as_ref().and_then(|w| w.get(&self.0)) {
            let _ = tx.send(());
        }
    }
}

/// A KWin script that stays loaded and calls back when the active window changes, or the active
/// window's caption, maximize, full screen, minimize or keep-above state does. Unloaded on drop.
/// If KWin restarts (`kwin_wayland --replace`, a crash), the script is gone with it: the watch
/// loads it again when `org.kde.KWin` gets an owner again.
pub struct Watch {
    id: u64,
    plugin: String,
    path: String,
    file: std::path::PathBuf,
    /// The connection that listens for KWin coming back; closing it ends that thread.
    restart: Option<(Connection, std::sync::Arc<std::sync::atomic::AtomicBool>)>,
}

/// Reload the watch script whenever KWin's bus name gets a new owner.
fn follow_restarts(file: std::path::PathBuf, plugin: String, tick: Sender<()>) -> Option<(Connection, std::sync::Arc<std::sync::atomic::AtomicBool>)> {
    let conn = Connection::session().ok()?;
    let rule = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender("org.freedesktop.DBus")
        .and_then(|b| b.interface("org.freedesktop.DBus"))
        .and_then(|b| b.member("NameOwnerChanged"))
        .and_then(|b| b.arg(0, "org.kde.KWin"))
        .ok()?
        .build();
    let messages = zbus::blocking::MessageIterator::for_match_rule(rule, &conn, Some(4)).ok()?;
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let stopped = stop.clone();
    std::thread::Builder::new()
        .name("nervedeck-os-kwin-restart".into())
        .spawn(move || {
            for m in messages {
                let Ok(m) = m else { break };
                if stopped.load(Ordering::Relaxed) {
                    break;
                }
                let Ok((_, _, new_owner)) = m.body().deserialize::<(String, String, String)>() else { continue };
                if new_owner.is_empty() {
                    continue; // KWin went away; wait for it to come back
                }
                // Scripting is up a moment after the name is taken.
                std::thread::sleep(Duration::from_millis(1500));
                if let Ok(c) = bus::session() {
                    let _turn = turn();
                    let _ = load(&c, &file, &plugin);
                }
                let _ = tick.send(());
            }
        })
        .ok()?;
    Some((conn, stop))
}

pub fn watch(tick: Sender<()>) -> Result<Watch> {
    let conn = bus::session()?;
    let service = conn.unique_name().ok_or_else(|| Error::msg("D-Bus: no unique name"))?.to_string();
    let id = SEQ.fetch_add(1, Ordering::Relaxed);
    let path = format!("/dev/nervedeck/KWinWatch{id}");
    conn.object_server().at(path.as_str(), WatchObject(id)).map_err(|e| Error::msg(format!("Could not register with D-Bus: {e}")))?;
    WATCHERS.lock().unwrap().get_or_insert_with(HashMap::new).insert(id, tick);
    let plugin = format!("nervedeck-watch-{}-{id}", std::process::id());
    let file = script_dir().join(format!("{plugin}.js"));
    let mut w = Watch { id, plugin, path, file, restart: None };
    let js = format!("const SERVICE = {}; const PATH = {}; const IFACE = {};\n{WATCH_JS}", json!(service), json!(w.path), json!(WATCH_IFACE));
    std::fs::write(&w.file, js)?;
    let turn = turn();
    load(&conn, &w.file, &w.plugin)?;
    drop(turn);
    w.restart = follow_restarts(w.file.clone(), w.plugin.clone(), tick_for(id));
    Ok(w)
}

/// The watcher's tick sender, for the restart thread.
fn tick_for(id: u64) -> Sender<()> {
    let (dead, _) = std::sync::mpsc::channel();
    WATCHERS.lock().unwrap().as_ref().and_then(|w| w.get(&id).cloned()).unwrap_or(dead)
}

impl Drop for Watch {
    fn drop(&mut self) {
        if let Some((conn, stop)) = self.restart.take() {
            stop.store(true, Ordering::Relaxed);
            let _ = conn.close();
        }
        if let Ok(conn) = bus::session() {
            unload(&conn, &self.plugin);
            let _ = conn.object_server().remove::<WatchObject, _>(self.path.as_str());
        }
        let _ = std::fs::remove_file(&self.file);
        if let Some(w) = WATCHERS.lock().unwrap().as_mut() {
            w.remove(&self.id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_quotes_its_inputs() {
        let s = script("move", &json!({"id": "{a\"b}"}), "1-2", ":1.42");
        assert!(s.starts_with("const CMD = \"move\"; const ARGS = {\"id\":\"{a\\\"b}\"}; const TOKEN = \"1-2\";"));
        assert!(s.contains("callDBus(\":1.42\", \"/dev/nervedeck/KWinBridge\", \"dev.nervedeck.KWinBridge\", \"Reply\""));
        assert!(s.contains("function run(cmd, a)"));
    }

    #[test]
    fn a_turn_is_waited_for_but_not_for_ever() {
        let path = std::env::temp_dir().join(format!("nervedeck-test-turn-{}.lock", std::process::id()));
        let first = turn_at(&path, Duration::ZERO).expect("nobody has it");
        let started = Instant::now();
        assert!(turn_at(&path, Duration::from_millis(60)).is_none(), "it is taken");
        assert!(started.elapsed() >= Duration::from_millis(60));
        let ends = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(40));
            drop(first);
        });
        assert!(turn_at(&path, Duration::from_secs(10)).is_some(), "it is free again");
        ends.join().unwrap();
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn places_that_are_taken() {
        let xml = "<node>\n  <interface name=\"org.kde.kwin.Scripting\"/>\n  <node name=\"Script0\"/>\n  <node name=\"Script12\"/>\n  <node name=\"Scripts\"/>\n</node>";
        assert_eq!(taken(xml), [0, 12]);
        assert_eq!(taken(""), [] as [i32; 0]);
    }

    /// A script that stays while one before it goes keeps the place the next one would get.
    /// `cargo test -p nervedeck-os live_place -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_place_is_taken() {
        let conn = bus::session().unwrap();
        let file = script_dir().join("nervedeck-test-place.js");
        std::fs::write(&file, "const nothing = 0;\n").unwrap();
        let names = ["nervedeck-test-a", "nervedeck-test-b", "nervedeck-test-c", "nervedeck-test-d"];
        for name in names {
            let _turn = turn();
            load(&conn, &file, name).unwrap();
        }
        unload(&conn, names[0]);
        unload(&conn, names[1]);
        let answers: Vec<_> = (0..3).map(|_| call("list", &json!({}))).collect();
        unload(&conn, names[2]);
        unload(&conn, names[3]);
        let _ = std::fs::remove_file(&file);
        assert!(answers.iter().all(|a| a.as_ref().is_ok_and(Value::is_array)), "{answers:?}");
        let xml: String = bus::call(&conn, "org.kde.KWin", "/Scripting", "org.freedesktop.DBus.Introspectable", "Introspect", &()).unwrap();
        assert_eq!(taken(&xml), [] as [i32; 0], "nothing of ours stays loaded");
    }

    /// Asks the running KWin many things at the same time; changes nothing.
    /// `cargo test -p nervedeck-os live_many -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_many_at_once() {
        let ask = |n: usize| {
            let started = Instant::now();
            let answer = call(if n % 2 == 0 { "list" } else { "cursor" }, &json!({}));
            let right = answer.as_ref().is_ok_and(|v| if n % 2 == 0 { v.is_array() } else { v["x"].is_number() });
            (!right).then(|| format!("{answer:?} after {:?}", started.elapsed()))
        };
        let threads: Vec<_> = (0..4).map(|n| std::thread::spawn(move || (0..50).filter_map(|_| ask(n)).collect::<Vec<_>>())).collect();
        let wrong: Vec<String> = threads.into_iter().flat_map(|t| t.join().unwrap()).collect();
        assert!(wrong.is_empty(), "{} of 200 went wrong, like {:?}", wrong.len(), &wrong[..wrong.len().min(6)]);
    }
}
