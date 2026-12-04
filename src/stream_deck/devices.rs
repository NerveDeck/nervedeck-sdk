//! `streamDeck.devices`.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use nervedeck_contract::event::Event;
use nervedeck_contract::registration::{RegistrationInfo, Size};

use super::actions::{self, Action};
use super::{connection, requires_version, Disposable};
use crate::error::Result;
use crate::events::DeviceEvent;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceType {
    StreamDeck = 0,
    StreamDeckMini = 1,
    StreamDeckXl = 2,
    StreamDeckMobile = 3,
    CorsairGKeys = 4,
    StreamDeckPedal = 5,
    CorsairVoyager = 6,
    StreamDeckPlus = 7,
    ScufController = 8,
    StreamDeckNeo = 9,
    StreamDeckStudio = 10,
    VirtualStreamDeck = 11,
    Galleon100Sd = 12,
    StreamDeckPlusXl = 13,
}

impl DeviceType {
    fn from_number(n: u32) -> Option<Self> {
        use DeviceType::*;
        [StreamDeck, StreamDeckMini, StreamDeckXl, StreamDeckMobile, CorsairGKeys, StreamDeckPedal, CorsairVoyager, StreamDeckPlus, ScufController, StreamDeckNeo, StreamDeckStudio, VirtualStreamDeck, Galleon100Sd, StreamDeckPlusXl]
            .into_iter()
            .nth(n as usize)
    }
}

#[derive(Debug, Clone)]
struct State {
    name: String,
    size: Size,
    kind: Option<u32>,
    connected: bool,
}

fn store() -> &'static Mutex<HashMap<String, State>> {
    static STORE: OnceLock<Mutex<HashMap<String, State>>> = OnceLock::new();
    STORE.get_or_init(Default::default)
}

/// A device. Its properties are read as they are now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub id: String,
}

impl Device {
    fn state(&self) -> Option<State> {
        store().lock().unwrap().get(&self.id).cloned()
    }
    pub fn name(&self) -> String {
        self.state().map(|s| s.name).unwrap_or_default()
    }
    pub fn size(&self) -> Size {
        self.state().map_or(Size { columns: 0, rows: 0 }, |s| s.size)
    }
    pub fn kind(&self) -> Option<DeviceType> {
        self.state().and_then(|s| s.kind).and_then(DeviceType::from_number)
    }
    pub fn is_connected(&self) -> bool {
        self.state().is_some_and(|s| s.connected)
    }
    /// The placed actions on this device.
    pub fn actions(&self) -> Vec<Action> {
        actions::all().into_iter().filter(|a| a.device().id == self.id).collect()
    }
}

pub(crate) fn handle(id: &str) -> Device {
    Device { id: id.into() }
}

/// The devices the app listed at start (not yet connected, as in Elgato's SDK).
pub(crate) fn seed(info: &RegistrationInfo) {
    let mut all = store().lock().unwrap();
    for d in &info.devices {
        all.entry(d.id.clone()).or_insert(State { name: d.name.clone(), size: d.size, kind: Some(d.kind), connected: false });
    }
}

pub(crate) fn receive(event: &Event) {
    let mut all = store().lock().unwrap();
    match event {
        Event::DeviceDidConnect { device, device_info } => {
            all.insert(device.clone(), State { name: device_info.name.clone(), size: device_info.size, kind: device_info.kind, connected: true });
        }
        Event::DeviceDidChange { device, device_info } => {
            let connected = all.get(device).is_some_and(|s| s.connected);
            all.insert(device.clone(), State { name: device_info.name.clone(), size: device_info.size, kind: device_info.kind, connected });
        }
        Event::DeviceDidDisconnect { device } => {
            if let Some(s) = all.get_mut(device) {
                s.connected = false;
            }
        }
        _ => {}
    }
}

pub fn all() -> Vec<Device> {
    store().lock().unwrap().keys().map(|id| handle(id)).collect()
}

pub fn get_device_by_id(id: &str) -> Option<Device> {
    store().lock().unwrap().contains_key(id).then(|| handle(id))
}

pub fn on_device_did_connect(listener: impl Fn(DeviceEvent) + Send + Sync + 'static) -> Disposable {
    connection().listen(move |d| {
        if let Event::DeviceDidConnect { device, .. } = &d.event {
            listener(DeviceEvent { device: handle(device) });
        }
    })
}

pub fn on_device_did_disconnect(listener: impl Fn(DeviceEvent) + Send + Sync + 'static) -> Disposable {
    connection().listen(move |d| {
        if let Event::DeviceDidDisconnect { device } = &d.event {
            listener(DeviceEvent { device: handle(device) });
        }
    })
}

/// Needs Stream Deck 7.0.
pub fn on_device_did_change(listener: impl Fn(DeviceEvent) + Send + Sync + 'static) -> Result<Disposable> {
    requires_version(7, 0, "onDeviceDidChange")?;
    Ok(connection().listen(move |d| {
        if let Event::DeviceDidChange { device, .. } = &d.event {
            listener(DeviceEvent { device: handle(device) });
        }
    }))
}
