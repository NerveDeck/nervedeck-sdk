//! An idle plugin sleeps: its socket threads block on the app instead of waking to poll. A plugin
//! process each (the connection is one per process), so this is its own test file.

use std::net::TcpListener;
use std::time::Duration;

use nervedeck_sdk::contract::registration::Params;
use nervedeck_sdk::*;
use tungstenite::Message;

/// Voluntary context switches of every thread of this process (Linux: each one is a wakeup).
#[cfg(target_os = "linux")]
fn wakeups() -> u64 {
    std::fs::read_dir("/proc/self/task")
        .unwrap()
        .filter_map(|t| std::fs::read_to_string(t.ok()?.path().join("status")).ok())
        .filter_map(|s| s.lines().find_map(|l| l.strip_prefix("voluntary_ctxt_switches:")?.trim().parse::<u64>().ok()))
        .sum()
}

#[test]
fn an_idle_connection_does_not_wake_up_and_still_answers() {
    let dir = std::env::temp_dir().join(format!("nd-sdk-idle-{}", std::process::id())).join("com.x.idle.sdPlugin");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("manifest.json"), json!({"SDKVersion": 3, "Software": {"MinimumVersion": "7.1"}, "Actions": []}).to_string()).unwrap();
    std::env::set_current_dir(&dir).unwrap();

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let info = json!({"application": {"font": "x", "language": "en", "platform": "linux", "platformVersion": "1", "version": "7.1"},
        "devicePixelRatio": 1, "plugin": {"uuid": "com.x.idle", "version": "1"}, "devices": []});
    let params = Params { port, plugin_uuid: "UUID1".into(), register_event: "registerPlugin".into(), info: info.to_string() };
    let app = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        tungstenite::accept(stream).unwrap()
    });
    stream_deck::connect_with(params).unwrap();
    let mut ws = app.join().unwrap();
    assert!(matches!(ws.read().unwrap(), Message::Text(t) if t.contains("registerPlugin")));

    // Idle for a second. Polling every 5 ms would be ~200 wakeups.
    #[cfg(target_os = "linux")]
    {
        let before = wakeups();
        std::thread::sleep(Duration::from_secs(1));
        let woke = wakeups() - before;
        assert!(woke < 20, "an idle plugin woke up {woke} times in a second");
    }

    // Both directions still work after the idle time, and a ping is answered.
    ws.send(Message::Ping(b"hi".to_vec().into())).unwrap();
    stream_deck::system::open_url("https://example.com");
    let mut got_pong = false;
    let mut got_open = false;
    while !(got_pong && got_open) {
        match ws.read().unwrap() {
            Message::Pong(p) => got_pong = p.as_ref() == b"hi",
            Message::Text(t) => got_open = t.contains("openUrl"),
            _ => {}
        }
    }
    ws.close(None).unwrap();
    let _ = ws.flush();
}
