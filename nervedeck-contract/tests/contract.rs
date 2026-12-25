//! Samples are shaped like the examples in Elgato's open SDK docs.
use nervedeck_contract::command::Command;
use nervedeck_contract::event::Event;
use nervedeck_contract::manifest::Manifest;
use nervedeck_contract::registration::{Params, RegistrationInfo};
use nervedeck_contract::Controller;
use serde_json::json;

fn args(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn params_in_any_order_unknown_ignored() {
    let p = Params::parse(args(&["-info", "{}", "-extra", "x", "-registerEvent", "reg", "-port", "28196", "-pluginUUID", "ABC"])).unwrap();
    assert_eq!((p.port, p.plugin_uuid.as_str(), p.register_event.as_str()), (28196, "ABC", "reg"));
    assert_eq!(serde_json::to_value(p.register()).unwrap(), json!({"event": "reg", "uuid": "ABC"}));
    assert!(Params::parse(args(&["-port", "1"])).is_err());
}

#[test]
fn registration_info_stream_deck_and_nervedeck() {
    let sd = json!({"application": {"font": "Segoe UI", "language": "en", "platform": "windows", "platformVersion": "10", "version": "7.1"},
        "colors": {"buttonMouseOverBackgroundColor": "#1", "buttonPressedBackgroundColor": "#2", "buttonPressedBorderColor": "#3", "buttonPressedTextColor": "#4", "highlightColor": "#5"},
        "devicePixelRatio": 2, "devices": [{"id": "d", "name": "SD", "size": {"columns": 5, "rows": 3}, "type": 0}],
        "plugin": {"uuid": "com.x", "version": "1.0.0.0"}});
    let i: RegistrationInfo = serde_json::from_value(sd.clone()).unwrap();
    assert!(i.nervedeck.is_none() && !i.has_extension("actionContent"), "Stream Deck announces no extensions");
    assert_eq!(serde_json::to_value(&i).unwrap()["application"]["platform"], "windows");
    let mut bd = sd;
    bd["nervedeck"] = json!({"version": "0.1.0", "extensions": ["actionContent"]});
    let i: RegistrationInfo = serde_json::from_value(bd).unwrap();
    assert!(i.has_extension("actionContent") && !i.has_extension("nothing"));
}

#[test]
fn key_and_dial_events() {
    let key: Event = serde_json::from_value(json!({"action": "com.x.a", "context": "c1", "device": "d", "event": "keyDown",
        "payload": {"controller": "Keypad", "coordinates": {"column": 1, "row": 0}, "isInMultiAction": false, "resources": {}, "settings": {"a": 1}, "state": 0}})).unwrap();
    assert_eq!(key.context(), Some("c1"));
    assert!(matches!(&key, Event::KeyDown { payload, .. } if payload.item.is_none() && payload.settings["a"] == 1));
    let dial: Event = serde_json::from_value(json!({"action": "a", "context": "c2", "device": "d", "event": "dialRotate",
        "payload": {"controller": "Encoder", "coordinates": {"column": 0, "row": 0}, "pressed": false, "resources": {}, "settings": {}, "ticks": -3}})).unwrap();
    assert!(matches!(dial, Event::DialRotate { payload, .. } if payload.ticks == Some(-3) && payload.controller == Some(Controller::Encoder)));
}

#[test]
fn multi_action_has_no_coordinates() {
    let e: Event = serde_json::from_value(json!({"action": "a", "context": "c", "device": "d", "event": "keyUp",
        "payload": {"controller": "Keypad", "isInMultiAction": true, "resources": {}, "settings": {}, "userDesiredState": 1}})).unwrap();
    assert!(matches!(e, Event::KeyUp { payload, .. } if payload.is_in_multi_action && payload.coordinates.is_none() && payload.user_desired_state == Some(1)));
}

#[test]
fn simple_and_unknown_events() {
    assert!(matches!(serde_json::from_value::<Event>(json!({"event": "systemDidWakeUp"})).unwrap(), Event::SystemDidWakeUp {}));
    assert!(matches!(serde_json::from_value::<Event>(json!({"event": "applicationDidLaunch", "payload": {"application": "obs"}})).unwrap(), Event::ApplicationDidLaunch { .. }));
    assert_eq!(serde_json::from_value::<Event>(json!({"event": "someFutureThing", "x": 1})).unwrap(), Event::Unknown);
    assert!(matches!(serde_json::from_value::<Event>(json!({"event": "sendToPlugin", "action": "a", "context": "c", "payload": {"k": 1}})).unwrap(), Event::SendToPlugin { .. }));
}

#[test]
fn commands_serialize_as_documented() {
    let c = Command::SetTitle { context: "c".into(), payload: nervedeck_contract::command::TitlePayload { title: Some("Hi".into()), ..Default::default() } };
    assert_eq!(serde_json::to_value(c).unwrap(), json!({"event": "setTitle", "context": "c", "payload": {"title": "Hi"}}));
    let c = Command::SetImage { context: "c".into(), payload: nervedeck_contract::command::ImagePayload { image: Some("data:image/png;base64,AA".into()), state: Some(1), target: Some(nervedeck_contract::Target::HARDWARE) } };
    assert_eq!(serde_json::to_value(c).unwrap()["payload"], json!({"image": "data:image/png;base64,AA", "state": 1, "target": 1}));
    assert_eq!(serde_json::to_value(Command::ShowOk { context: "c".into() }).unwrap(), json!({"event": "showOk", "context": "c"}));
    let g = Command::GetSettings { context: "c".into(), id: None };
    assert_eq!(serde_json::to_value(g).unwrap(), json!({"event": "getSettings", "context": "c"}));
    let back: Command = serde_json::from_value(json!({"event": "setFeedback", "context": "c", "payload": {"value": "5", "indicator": {"value": 40}}})).unwrap();
    assert!(matches!(back, Command::SetFeedback { .. }));
}

#[test]
fn set_action_content_extension_round_trips() {
    let j = json!({"event": "setActionContent", "context": "c", "payload": {"items": [{"id": "a", "title": "One"}, {"id": "b", "image": "data:image/svg+xml;base64,AA", "state": 1}]}});
    let c: Command = serde_json::from_value(j.clone()).unwrap();
    assert_eq!(serde_json::to_value(&c).unwrap(), j);
    let pick: Event = serde_json::from_value(json!({"action": "a", "context": "c", "device": "d", "event": "keyDown",
        "payload": {"controller": "Keypad", "coordinates": {"column": 0, "row": 0}, "isInMultiAction": false, "resources": {}, "settings": {}, "item": "b"}})).unwrap();
    assert!(matches!(pick, Event::KeyDown { payload, .. } if payload.item.as_deref() == Some("b")));
}

#[test]
fn manifest_basic_dial_and_headless() {
    let m = Manifest::parse(r##"{"$schema":"https://schemas.elgato.com/streamdeck/plugins/manifest.json","Actions":[
        {"Icon":"i","Name":"One","States":[{"Image":"s"}],"UUID":"com.x.one"},
        {"Icon":"i","Name":"Dial","Controllers":["Keypad","Encoder"],"Encoder":{"background":"bg","layout":"$B1","TriggerDescription":{"Push":"Play","Rotate":"Volume"}},"States":[{"Image":"s"}],"UUID":"com.x.two"}],
        "Author":"A","CodePath":"bin/plugin.js","Description":"d","Icon":"p","Name":"T","Nodejs":{"Version":"24"},
        "OS":[{"Platform":"mac","MinimumVersion":"13"},{"Platform":"windows","MinimumVersion":"10"}],"UUID":"com.x","Version":"1.0.0.0","SDKVersion":2,"Software":{"MinimumVersion":"7.1"},
        "ApplicationsToMonitor":{"mac":["com.a"],"windows":["a.exe"]}}"##).unwrap();
    assert_eq!(m.actions[0].controllers(), vec![Controller::Keypad]);
    assert_eq!(m.actions[1].controllers(), vec![Controller::Keypad, Controller::Encoder]);
    assert_eq!(m.actions[1].encoder.as_ref().unwrap().layout.as_deref(), Some("$B1"));
    assert!(m.runs_on("mac") && !m.runs_on("linux") && !m.is_headless());
    assert_eq!(m.code_path_for("windows"), "bin/plugin.js");
    let h = Manifest::parse(r#"{"UUID":"com.dev","Name":"Device","Version":"1","CodePath":"dev","OS":[{"Platform":"linux","MinimumVersion":"1"}]}"#).unwrap();
    assert!(h.is_headless() && h.runs_on("linux"));
}

/// The on-demand device extension in a manifest, and that a manifest without it is written as before.
#[test]
fn a_manifest_can_bring_an_on_demand_device_for_a_layout_of_the_host() {
    use nervedeck_contract::manifest::Devices;
    let d: Devices = serde_json::from_value(serde_json::json!({ "HostLayouts": ["radial"], "OnDemand": true })).unwrap();
    assert!(d.on_demand && d.layouts.is_empty());
    assert_eq!(d.host_layouts, ["radial"]);
    let hardware: Devices = serde_json::from_value(serde_json::json!({ "Layouts": [] })).unwrap();
    assert_eq!(serde_json::to_value(&hardware).unwrap(), serde_json::json!({ "Layouts": [] }));
}
