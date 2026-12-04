//! The SDK against a fake app: a WebSocket server that plays Stream Deck's side. The connection is
//! one per process (as `streamDeck` is in TypeScript), so this is one story.

use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{channel, Sender};
use std::sync::Mutex;
use std::time::Duration;

use nervedeck_sdk::contract::registration::Params;
use nervedeck_sdk::*;
use tungstenite::{Message, WebSocket};

struct Counter(Mutex<Sender<String>>);

impl Counter {
    fn saw(&self, what: impl Into<String>) {
        let _ = self.0.lock().unwrap().send(what.into());
    }
}

impl SingletonAction for Counter {
    fn manifest_id(&self) -> &str {
        "com.x.demo.counter"
    }
    fn on_will_appear(&self, ev: WillAppearEvent) {
        ev.action.as_key().unwrap().set_title(Some(&ev.payload.settings["n"].to_string()));
    }
    fn on_key_down(&self, ev: KeyDownEvent) {
        // Cached from willAppear: nothing is asked of the app.
        let mut s = ev.action.get_settings().unwrap();
        s.insert("n".into(), json!(s["n"].as_i64().unwrap() + 1));
        ev.action.set_settings(s);
        // The cache was dropped by the save, so this one asks.
        let n = ev.action.get_settings().unwrap()["n"].clone();
        ev.action.set_title(Some(&n.to_string()));
        ev.action.show_ok();
    }
    fn on_did_receive_settings(&self, ev: DidReceiveSettingsEvent) {
        self.saw(format!("settings {}", ev.payload.settings["n"]));
    }
    fn on_send_to_plugin(&self, ev: SendToPluginEvent) {
        stream_deck::ui::send_to_property_inspector(json!({ "echo": ev.payload }));
    }
    fn on_will_disappear(&self, _: WillDisappearEvent) {
        self.saw(format!("gone, {} left", self.actions().len()));
    }
}

fn read(ws: &mut WebSocket<TcpStream>) -> Value {
    loop {
        if let Message::Text(t) = ws.read().unwrap() {
            return serde_json::from_str(&t).unwrap();
        }
    }
}

fn send(ws: &mut WebSocket<TcpStream>, v: Value) {
    ws.send(Message::text(v.to_string())).unwrap();
}

fn key_event(event: &str, n: i64) -> Value {
    json!({"event": event, "action": "com.x.demo.counter", "context": "c1", "device": "d1",
        "payload": {"controller": "Keypad", "coordinates": {"column": 1, "row": 0}, "isInMultiAction": false, "resources": {}, "settings": {"n": n}}})
}

#[test]
fn a_plugin_from_start_to_close() {
    // The plugin runs from its package folder, which holds the manifest and translations.
    let dir = std::env::temp_dir().join(format!("bd-sdk-{}", std::process::id())).join("com.x.demo.sdPlugin");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("manifest.json"), json!({"SDKVersion": 3, "Software": {"MinimumVersion": "7.1"}, "Actions": [{"UUID": "com.x.demo.counter"}]}).to_string()).unwrap();
    std::fs::write(dir.join("de.json"), json!({"Localization": {"menu": {"open": "Öffnen"}}}).to_string()).unwrap();
    std::fs::write(dir.join("en.json"), json!({"Localization": {"bye": "Bye"}}).to_string()).unwrap();
    std::env::set_current_dir(&dir).unwrap();

    let (seen, heard) = channel();
    struct Unknown;
    impl SingletonAction for Unknown {
        fn manifest_id(&self) -> &str {
            "com.x.demo.nope"
        }
    }
    assert!(stream_deck::actions::register_action(Unknown).is_err(), "not in the manifest");
    stream_deck::actions::register_action(Counter(Mutex::new(seen.clone()))).unwrap();
    let global = seen.clone();
    let global = Mutex::new(global);
    stream_deck::settings::on_did_receive_global_settings(move |ev| {
        let _ = global.lock().unwrap().send(format!("global {}", ev.settings["k"]));
    });
    let link = Mutex::new(seen.clone());

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let info = json!({"application": {"font": "x", "language": "de", "platform": "linux", "platformVersion": "1", "version": "7.1"},
        "devicePixelRatio": 1, "plugin": {"uuid": "com.x.demo", "version": "1"},
        "devices": [{"id": "d1", "name": "Deck", "type": 0, "size": {"columns": 5, "rows": 3}}]});
    let params = Params { port, plugin_uuid: "UUID1".into(), register_event: "registerPlugin".into(), info: info.to_string() };

    let app = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        tungstenite::accept(stream).unwrap()
    });
    stream_deck::connect_with(params).unwrap();
    stream_deck::system::on_did_receive_deep_link(move |ev| {
        let _ = link.lock().unwrap().send(format!("link {} {}", ev.url.path, ev.url.query_parameters["code"]));
    })
    .unwrap();
    let mut ws = app.join().unwrap();
    let next = || heard.recv_timeout(Duration::from_secs(5)).unwrap();

    assert_eq!(read(&mut ws), json!({"event": "registerPlugin", "uuid": "UUID1"}));
    assert_eq!(stream_deck::i18n().t("menu.open"), "Öffnen");
    assert_eq!(stream_deck::i18n().t("bye"), "Bye", "falls back to English");
    assert_eq!(stream_deck::i18n().t("no.such"), "no.such");

    let device = stream_deck::devices::get_device_by_id("d1").unwrap();
    assert!(!device.is_connected(), "listed at start, not yet connected");
    send(&mut ws, json!({"event": "deviceDidConnect", "device": "d1", "deviceInfo": {"name": "Deck", "type": 0, "size": {"columns": 5, "rows": 3}}}));
    send(&mut ws, key_event("willAppear", 4));
    assert_eq!(read(&mut ws), json!({"event": "setTitle", "context": "c1", "payload": {"title": "4"}}));
    assert!(device.is_connected());
    assert_eq!(device.actions().len(), 1);

    send(&mut ws, key_event("keyDown", 4));
    assert_eq!(read(&mut ws), json!({"event": "setSettings", "context": "c1", "payload": {"n": 5}}));
    let get = read(&mut ws);
    assert_eq!(get["event"], "getSettings");
    let mut answer = key_event("didReceiveSettings", 5);
    answer["id"] = get["id"].clone();
    send(&mut ws, answer);
    assert_eq!(read(&mut ws)["payload"]["title"], "5");
    assert_eq!(read(&mut ws), json!({"event": "showOk", "context": "c1"}));

    // A change made in the inspector (no id) reaches the action; the answer above did not.
    send(&mut ws, key_event("didReceiveSettings", 9));
    assert_eq!(next(), "settings 9");

    // Nothing is sent to an inspector that is not open.
    let ping = json!({"event": "sendToPlugin", "action": "com.x.demo.counter", "context": "c1", "payload": "hi"});
    send(&mut ws, json!({"event": "propertyInspectorDidAppear", "action": "com.x.demo.counter", "context": "c1", "device": "d1"}));
    send(&mut ws, ping);
    assert_eq!(read(&mut ws), json!({"event": "sendToPropertyInspector", "context": "c1", "payload": {"echo": "hi"}}));

    let global = std::thread::spawn(|| stream_deck::settings::get_global_settings().unwrap()["k"].clone());
    let get = read(&mut ws);
    assert_eq!((get["event"].as_str(), get["context"].as_str()), (Some("getGlobalSettings"), Some("UUID1")));
    send(&mut ws, json!({"event": "didReceiveGlobalSettings", "id": get["id"], "payload": {"settings": {"k": 1}}}));
    assert_eq!(global.join().unwrap(), 1);
    send(&mut ws, json!({"event": "didReceiveGlobalSettings", "payload": {"settings": {"k": 2}}}));
    assert_eq!(next(), "global 2");

    send(&mut ws, json!({"event": "didReceiveDeepLink", "payload": {"url": "/auth?code=a%20b#x"}}));
    assert_eq!(next(), "link /auth a b");

    assert!(device_plugin::detach("d9").is_err(), "this app announced no devices");

    send(&mut ws, key_event("willDisappear", 9));
    assert_eq!(next(), "gone, 0 left");

    ws.close(None).unwrap();
    while ws.read().is_ok() {}
    stream_deck::wait();

    stream_deck::logger().create_scope("test").warn("written");
    let text = std::fs::read_to_string("logs/com.x.demo.0.log").unwrap();
    assert!(text.contains(" WARN  test: written"), "{text}");
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
}
