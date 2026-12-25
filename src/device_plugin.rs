//! **NerveDeck extension** (`devices`), not part of Elgato's SDK: a headless plugin that brings
//! hardware. Everything here fails, and nothing is sent, in a host that did not announce it.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use nervedeck_contract::command::Command;
use nervedeck_contract::event::Event;
use nervedeck_contract::ext::names;
pub use nervedeck_protocol::device::{on_demand, DeviceAttach, DeviceEvent};
use serde_json::{json, Value};

use crate::error::{Error, Result};
use crate::stream_deck::{self, connection, logger};

type Answer = std::result::Result<Value, String>;
type EventListener = Box<dyn Fn(DeviceEvent) + Send>;

fn waiting() -> &'static Mutex<HashMap<String, Sender<Answer>>> {
    static WAITING: OnceLock<Mutex<HashMap<String, Sender<Answer>>>> = OnceLock::new();
    WAITING.get_or_init(Default::default)
}

/// Device events go to their own thread: a listener may block on device calls.
static LISTENER: Mutex<Option<Sender<DeviceEvent>>> = Mutex::new(None);

/// Whether this host has devices.
pub fn is_supported() -> bool {
    stream_deck::info().is_ok_and(|i| i.has_extension(names::DEVICES))
}

/// Whether this host summons on-demand devices ([`on_demand`]).
pub fn is_on_demand_supported() -> bool {
    stream_deck::info().is_ok_and(|i| i.has_extension(names::DEVICES_ON_DEMAND))
}

/// Hear what the devices of this plugin should show. One listener; call before `connect()`.
pub fn on_event(listener: impl Fn(DeviceEvent) + Send + 'static) {
    let (tx, rx) = channel::<DeviceEvent>();
    let listener: EventListener = Box::new(listener);
    std::thread::spawn(move || {
        for ev in rx {
            listener(ev);
        }
    });
    *LISTENER.lock().unwrap() = Some(tx);
}

pub(crate) fn receive(event: &Event) -> bool {
    match event {
        Event::DeviceResult { id, ok, value, error } => {
            if let Some(w) = waiting().lock().unwrap().remove(id) {
                let _ = w.send(if *ok { Ok(value.clone()) } else { Err(error.clone().unwrap_or_else(|| "refused".into())) });
            }
            true
        }
        Event::DeviceEvent { payload } => {
            match serde_json::from_value(payload.clone()) {
                Ok(d) => {
                    if let Some(tx) = LISTENER.lock().unwrap().as_ref() {
                        let _ = tx.send(d);
                    }
                }
                Err(e) => logger().warn(format!("unknown device event: {e}")),
            }
            true
        }
        _ => false,
    }
}

/// How long a device call waits for the host's answer.
const TIMEOUT: Duration = Duration::from_secs(15);

fn call(command: impl FnOnce(String) -> Command) -> Result<Value> {
    if !is_supported() {
        return Err(Error::msg("this host has no devices"));
    }
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let id = format!("d{}", NEXT.fetch_add(1, Ordering::Relaxed));
    let (tx, rx) = channel();
    waiting().lock().unwrap().insert(id.clone(), tx);
    connection().send(&command(id.clone()));
    let out = rx.recv_timeout(TIMEOUT).unwrap_or_else(|_| Err("the host did not answer".into()));
    waiting().lock().unwrap().remove(&id);
    out.map_err(Error::msg)
}

/// Tell the host a device was plugged in. Blocks for the answer.
pub fn attach(device: &DeviceAttach) -> Result {
    let payload = serde_json::to_value(device)?;
    call(|id| Command::DeviceAttach { id, payload }).map(|_| ())
}

pub fn detach(device_id: &str) -> Result {
    let payload = json!({ "device_id": device_id });
    call(|id| Command::DeviceDetach { id, payload }).map(|_| ())
}

/// What a device's user asked or did: `deck_view_open`, `deck_view_intent` or (an on-demand device)
/// `deck_view_close`. Returns the answer.
pub fn command(device_id: &str, cmd: &str, params: Value) -> Result<Value> {
    let payload = json!({ "device_id": device_id, "cmd": cmd, "params": params });
    call(|id| Command::DeviceCommand { id, payload })
}
