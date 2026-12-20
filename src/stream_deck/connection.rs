//! The WebSocket to the app. The reader thread keeps the stores and answers waiting requests; a writer
//! thread sends queued commands; event listeners run on ordered worker threads, one per key or dial
//! and one for everything else. Both socket threads block (no polling), so an idle plugin uses no CPU.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::Duration;

use nervedeck_contract::command::Command;
use nervedeck_contract::event::Event;
use nervedeck_contract::registration::{Params, RegistrationInfo};
use tungstenite::protocol::Role;
use tungstenite::{Message, WebSocket};

use super::{actions, devices, logger, settings, ui};
use crate::error::{Error, Result};

/// An idle worker thread exits after this long.
const WORKER_IDLE: Duration = Duration::from_secs(30);
/// How long a request waits for the app's answer.
pub(crate) const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

/// An event as listeners get it: with the action it is about as it was when the event arrived.
#[derive(Clone)]
pub(crate) struct Dispatch {
    pub event: Event,
    pub action: Option<actions::Action>,
}

type Listener = Arc<dyn Fn(&Dispatch) + Send + Sync>;
type Matcher = Box<dyn Fn(&Event) -> bool + Send>;
type Job = Box<dyn FnOnce() + Send>;

/// A listener's registration. Dropping it changes nothing; call [`Disposable::dispose`] to stop.
pub struct Disposable(u64);

impl Disposable {
    pub fn dispose(&self) {
        connection().listeners.lock().unwrap().retain(|(id, _)| *id != self.0);
    }
}

pub(crate) struct Connection {
    params: OnceLock<Params>,
    info: OnceLock<RegistrationInfo>,
    outgoing: Sender<String>,
    unsent: Mutex<Option<Receiver<String>>>,
    listeners: Mutex<Vec<(u64, Listener)>>,
    waiting: Mutex<Vec<(u64, Matcher, Sender<Event>)>>,
    workers: Mutex<HashMap<String, Sender<Job>>>,
    next_id: AtomicU64,
    closed: (Mutex<bool>, Condvar),
}

pub(crate) fn connection() -> &'static Connection {
    static CONNECTION: OnceLock<Connection> = OnceLock::new();
    CONNECTION.get_or_init(|| {
        let (outgoing, unsent) = channel();
        Connection {
            params: OnceLock::new(),
            info: OnceLock::new(),
            outgoing,
            unsent: Mutex::new(Some(unsent)),
            listeners: Default::default(),
            waiting: Default::default(),
            workers: Default::default(),
            next_id: AtomicU64::new(1),
            closed: Default::default(),
        }
    })
}

/// The registration information the app started the plugin with (`streamDeck.info`).
pub fn info() -> Result<&'static RegistrationInfo> {
    let c = connection();
    if let Some(i) = c.info.get() {
        return Ok(i);
    }
    let parsed = c.params()?.info().map_err(|e| Error::msg(format!("-info: {e}")))?;
    Ok(c.info.get_or_init(|| parsed))
}

/// Connect to the app with the command-line parameters it gave, and register. Returns once connected;
/// register actions and listeners before, and end `main` with [`wait`].
pub fn connect() -> Result {
    let params = connection().params()?.clone();
    connect_with(params)
}

/// [`connect`] with given parameters.
pub fn connect_with(params: Params) -> Result {
    let c = connection();
    let _ = c.params.set(params);
    let params = c.params()?.clone();
    settings::validate_settings_behavior()?;
    let info = info()?;
    devices::seed(info);
    let Some(unsent) = c.unsent.lock().unwrap().take() else { return Ok(()) };
    std::panic::set_hook(Box::new(|p| logger().error(format!("Process encountered uncaught exception: {p}"))));
    let tcp = TcpStream::connect(("127.0.0.1", params.port)).map_err(|e| Error::msg(format!("connect: {e}")))?;
    let _ = tcp.set_nodelay(true);
    let shared = Arc::new(Mutex::new(tcp.try_clone()?));
    let reader_side = Socket { read: tcp.try_clone()?, write: shared.clone() };
    let (mut ws, _) = tungstenite::client(format!("ws://127.0.0.1:{}", params.port), reader_side)
        .map_err(|e| Error::msg(format!("connect: {e}")))?;
    ws.send(Message::text(serde_json::to_string(&params.register())?)).map_err(|e| Error::msg(e.to_string()))?;
    // The writer has its own WebSocket over the same socket; it only ever sends.
    let mut out = WebSocket::from_raw_socket(Socket { read: tcp, write: shared }, Role::Client, None);
    std::thread::spawn(move || {
        for text in unsent.iter() {
            if let Err(e) = out.send(Message::text(text)) {
                logger().error(format!("send failed: {e}"));
                return;
            }
        }
    });
    std::thread::spawn(move || {
        if let Err(e) = c.pump(&mut ws) {
            logger().error(format!("connection lost: {e}"));
        }
        // The writer holds the socket too: close it for both, so the app sees it end now.
        let _ = ws.get_ref().read.shutdown(std::net::Shutdown::Both);
        *c.closed.0.lock().unwrap() = true;
        c.closed.1.notify_all();
    });
    Ok(())
}

/// The app's socket as each thread's WebSocket sees it: reads come from the socket (only the reader
/// thread reads), every write is one whole buffer under one lock, so the writer's frames and the
/// reader's replies (pongs, the close) never interleave.
struct Socket {
    read: TcpStream,
    write: Arc<Mutex<TcpStream>>,
}

impl Read for Socket {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.read.read(buf)
    }
}

impl Write for Socket {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.write.lock().unwrap().write_all(buf)?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.write.lock().unwrap().flush()
    }
}

/// Block until the app closes the connection.
pub fn wait() {
    let (closed, changed) = &connection().closed;
    let _done = changed.wait_while(closed.lock().unwrap(), |c| !*c).unwrap();
}

impl Connection {
    pub fn params(&self) -> Result<&Params> {
        if let Some(p) = self.params.get() {
            return Ok(p);
        }
        let parsed = Params::parse(std::env::args().skip(1)).map_err(|e| Error::msg(format!("Unable to establish a connection with Stream Deck, {e}")))?;
        Ok(self.params.get_or_init(|| parsed))
    }

    /// The context of plugin-wide commands.
    pub fn plugin_context(&self) -> String {
        self.params().map(|p| p.plugin_uuid.clone()).unwrap_or_default()
    }

    /// Queue a command; sent as soon as the socket is open.
    pub fn send(&self, command: &Command) {
        match serde_json::to_string(command) {
            Ok(s) => {
                logger().trace(&s);
                let _ = self.outgoing.send(s);
            }
            Err(e) => logger().error(e),
        }
    }

    pub fn request_id(&self) -> String {
        format!("r{}", self.next_id.fetch_add(1, Ordering::Relaxed))
    }

    /// Send `command` and wait for the first event `matches` accepts.
    pub fn request(&self, command: &Command, matches: impl Fn(&Event) -> bool + Send + 'static) -> Result<Event> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = channel();
        self.waiting.lock().unwrap().push((id, Box::new(matches), tx));
        self.send(command);
        let answer = rx.recv_timeout(REQUEST_TIMEOUT);
        self.waiting.lock().unwrap().retain(|(i, ..)| *i != id);
        answer.map_err(|_| Error::msg("The request timed out"))
    }

    pub fn listen(&self, listener: impl Fn(&Dispatch) + Send + Sync + 'static) -> Disposable {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        self.listeners.lock().unwrap().push((id, Arc::new(listener)));
        Disposable(id)
    }

    /// Read until the app closes the socket. Blocks between messages; tungstenite answers pings itself.
    fn pump(&'static self, ws: &mut WebSocket<Socket>) -> std::result::Result<(), String> {
        loop {
            match ws.read() {
                Ok(Message::Text(t)) => {
                    logger().trace(&t);
                    match serde_json::from_str::<Event>(&t) {
                        Ok(event) => self.receive(event),
                        Err(e) => logger().error(format!("Failed to parse message: {e}")),
                    }
                }
                Ok(Message::Close(_)) => return Ok(()),
                Ok(_) => {}
                Err(tungstenite::Error::Io(e)) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(tungstenite::Error::ConnectionClosed | tungstenite::Error::AlreadyClosed) => return Ok(()),
                Err(e) => return Err(e.to_string()),
            }
        }
    }

    fn receive(&'static self, event: Event) {
        // The device extension's traffic has its own listeners.
        if crate::device_plugin::receive(&event) {
            return;
        }
        devices::receive(&event);
        let action = actions::receive(&event);
        ui::receive(&event, action.as_ref());
        self.waiting.lock().unwrap().retain(|(_, matches, tx)| {
            let answered = matches(&event);
            if answered {
                let _ = tx.send(event.clone());
            }
            !answered
        });
        let listeners: Vec<Listener> = self.listeners.lock().unwrap().iter().map(|(_, l)| l.clone()).collect();
        if listeners.is_empty() {
            return;
        }
        let queue = event.context().unwrap_or("").to_string();
        let dispatch = Dispatch { event, action };
        self.run_ordered(queue, Box::new(move || {
            for l in listeners {
                if catch_unwind(AssertUnwindSafe(|| l(&dispatch))).is_err() {
                    logger().error("a listener panicked");
                }
            }
        }));
    }

    /// Run `job` after every job already queued for `key`, on that key's worker thread.
    pub fn run_ordered(&'static self, key: String, job: Job) {
        let mut workers = self.workers.lock().unwrap();
        let job = match workers.get(&key) {
            Some(tx) => match tx.send(job) {
                Ok(()) => return,
                Err(e) => e.0,
            },
            None => job,
        };
        let (tx, rx) = channel::<Job>();
        let _ = tx.send(job);
        workers.insert(key.clone(), tx);
        drop(workers);
        std::thread::spawn(move || loop {
            match rx.recv_timeout(WORKER_IDLE) {
                Ok(job) => job(),
                Err(RecvTimeoutError::Timeout) => {
                    // Senders enqueue under this lock, so nothing can slip in after the check.
                    let mut workers = self.workers.lock().unwrap();
                    match rx.try_recv() {
                        Ok(job) => {
                            drop(workers);
                            job();
                        }
                        Err(_) => {
                            workers.remove(&key);
                            return;
                        }
                    }
                }
                Err(RecvTimeoutError::Disconnected) => return,
            }
        });
    }
}
