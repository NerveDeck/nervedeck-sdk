//! `streamDeck.actions`, `SingletonAction` and the action objects.

use std::collections::{BTreeMap, HashMap};
use std::ops::Deref;
use std::sync::{Arc, Mutex, OnceLock};

use nervedeck_contract::command::{Command, ImagePayload, LayoutPayload, StatePayload, TitlePayload, TriggerDescriptionPayload};
use nervedeck_contract::event::{ActionPayload, Event};
use nervedeck_contract::{Controller, Coordinates, Target};

use super::devices::{self, Device};
use super::{connection, manifest, requires_version, settings, ui, Dispatch, Disposable};
use crate::error::{Error, Result};
use crate::events::*;
use crate::JsonObject;

/// `resources`: file paths by name.
pub type Resources = BTreeMap<String, String>;
/// `setTriggerDescription`: what turning, pushing and touching the dial do.
pub type TriggerDescriptionOptions = TriggerDescriptionPayload;

#[derive(Debug, Clone, Copy, Default)]
pub struct ImageOptions {
    pub state: Option<u32>,
    pub target: Option<Target>,
}
pub type TitleOptions = ImageOptions;

fn store() -> &'static Mutex<HashMap<String, Action>> {
    static STORE: OnceLock<Mutex<HashMap<String, Action>>> = OnceLock::new();
    STORE.get_or_init(Default::default)
}

/// Settings the app has sent for each placed action.
pub(crate) fn settings_cache() -> &'static Mutex<HashMap<String, JsonObject>> {
    static CACHE: OnceLock<Mutex<HashMap<String, JsonObject>>> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

/// What identifies a key or dial.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionContext {
    id: String,
    manifest_id: String,
    device: String,
    controller: Controller,
}

impl ActionContext {
    /// The instance's id (the `context`).
    pub fn id(&self) -> &str {
        &self.id
    }
    /// The action's UUID in `manifest.json`.
    pub fn manifest_id(&self) -> &str {
        &self.manifest_id
    }
    pub fn device(&self) -> Device {
        devices::handle(&self.device)
    }
    pub fn controller_type(&self) -> Controller {
        self.controller
    }
    pub fn is_key(&self) -> bool {
        self.controller == Controller::Keypad
    }
    pub fn is_dial(&self) -> bool {
        self.controller == Controller::Encoder
    }
    pub fn is_neo_infobar(&self) -> bool {
        self.controller == Controller::Neo
    }

    /// The settings: those the app last sent, else asked for.
    pub fn get_settings(&self) -> Result<JsonObject> {
        if !settings::use_legacy_settings_behavior() {
            if let Some(s) = settings_cache().lock().unwrap().get(&self.id) {
                return Ok(s.clone());
            }
        }
        let id = self.id.clone();
        let command = Command::GetSettings { context: self.id.clone(), id: Some(connection().request_id()) };
        match connection().request(&command, move |ev| matches!(ev, Event::DidReceiveSettings { context, .. } if *context == id))? {
            Event::DidReceiveSettings { payload, .. } => Ok(payload.settings),
            _ => Err(Error::msg("The request timed out")),
        }
    }

    pub fn set_settings(&self, value: JsonObject) {
        settings_cache().lock().unwrap().remove(&self.id);
        connection().send(&Command::SetSettings { context: self.id.clone(), payload: value });
    }

    pub fn get_resources(&self) -> Result<Resources> {
        requires_version(7, 1, "getResources")?;
        let id = self.id.clone();
        let command = Command::GetResources { context: self.id.clone(), id: Some(connection().request_id()) };
        match connection().request(&command, move |ev| matches!(ev, Event::DidReceiveResources { context, .. } if *context == id))? {
            Event::DidReceiveResources { payload, .. } => Ok(payload.resources),
            _ => Err(Error::msg("The request timed out")),
        }
    }

    pub fn set_resources(&self, resources: Resources) -> Result {
        requires_version(7, 1, "setResources")?;
        connection().send(&Command::SetResources { context: self.id.clone(), payload: resources });
        Ok(())
    }

    fn alert(&self) {
        connection().send(&Command::ShowAlert { context: self.id.clone() });
    }
    fn image(&self, image: Option<&str>, options: ImageOptions) {
        connection().send(&Command::SetImage { context: self.id.clone(), payload: ImagePayload { image: image.map(String::from), state: options.state, target: options.target } });
    }
    fn feedback(&self, feedback: JsonObject) {
        connection().send(&Command::SetFeedback { context: self.id.clone(), payload: feedback });
    }
    fn feedback_layout(&self, layout: &str) {
        connection().send(&Command::SetFeedbackLayout { context: self.id.clone(), payload: LayoutPayload { layout: layout.into() } });
    }
}

/// An action on a key.
#[derive(Debug, Clone)]
pub struct KeyAction {
    context: ActionContext,
    coordinates: Option<Coordinates>,
    in_multi_action: bool,
}

impl KeyAction {
    /// `None` inside a multi-action.
    pub fn coordinates(&self) -> Option<Coordinates> {
        self.coordinates
    }
    pub fn is_in_multi_action(&self) -> bool {
        self.in_multi_action
    }
    /// A path, a data URL or SVG; `None` goes back to the user's or the manifest's picture.
    pub fn set_image(&self, image: Option<&str>) {
        self.context.image(image, ImageOptions::default());
    }
    pub fn set_image_with(&self, image: Option<&str>, options: ImageOptions) {
        self.context.image(image, options);
    }
    pub fn set_state(&self, state: u32) {
        connection().send(&Command::SetState { context: self.id.clone(), payload: StatePayload { state } });
    }
    /// `None` goes back to the user's title.
    pub fn set_title(&self, title: Option<&str>) {
        self.set_title_with(title, TitleOptions::default());
    }
    pub fn set_title_with(&self, title: Option<&str>, options: TitleOptions) {
        connection().send(&Command::SetTitle { context: self.id.clone(), payload: TitlePayload { title: title.map(String::from), state: options.state, target: options.target } });
    }
    pub fn show_alert(&self) {
        self.context.alert();
    }
    pub fn show_ok(&self) {
        connection().send(&Command::ShowOk { context: self.id.clone() });
    }
}

/// An action on a dial and its part of the touch strip.
#[derive(Debug, Clone)]
pub struct DialAction {
    context: ActionContext,
    coordinates: Coordinates,
}

impl DialAction {
    pub fn coordinates(&self) -> Coordinates {
        self.coordinates
    }
    /// Layout items by key: a value, or a partial item.
    pub fn set_feedback(&self, feedback: JsonObject) {
        self.context.feedback(feedback);
    }
    pub fn set_feedback_layout(&self, layout: &str) {
        self.context.feedback_layout(layout);
    }
    pub fn set_image(&self, image: Option<&str>) {
        self.context.image(image, ImageOptions::default());
    }
    pub fn set_title(&self, title: &str) {
        self.context.feedback([("title".to_string(), title.into())].into_iter().collect());
    }
    /// `None` goes back to the manifest's descriptions.
    pub fn set_trigger_description(&self, descriptions: Option<TriggerDescriptionOptions>) {
        connection().send(&Command::SetTriggerDescription { context: self.id.clone(), payload: descriptions.unwrap_or_default() });
    }
    pub fn show_alert(&self) {
        self.context.alert();
    }
}

/// An action on the Neo's info bar.
#[derive(Debug, Clone)]
pub struct NeoInfobarAction {
    context: ActionContext,
    coordinates: Coordinates,
}

impl NeoInfobarAction {
    pub fn coordinates(&self) -> Coordinates {
        self.coordinates
    }
    pub fn set_feedback(&self, feedback: JsonObject) {
        self.context.feedback(feedback);
    }
    pub fn set_feedback_layout(&self, layout: &str) {
        self.context.feedback_layout(layout);
    }
}

macro_rules! derefs_to_context {
    ($($t:ty),*) => {$(
        impl Deref for $t {
            type Target = ActionContext;
            fn deref(&self) -> &ActionContext {
                &self.context
            }
        }
    )*};
}
derefs_to_context!(KeyAction, DialAction, NeoInfobarAction);

/// A placed action of any kind.
#[derive(Debug, Clone)]
pub enum Action {
    Key(KeyAction),
    Dial(DialAction),
    NeoInfobar(NeoInfobarAction),
}

impl Action {
    pub fn as_key(&self) -> Option<&KeyAction> {
        match self {
            Action::Key(a) => Some(a),
            _ => None,
        }
    }
    pub fn as_dial(&self) -> Option<&DialAction> {
        match self {
            Action::Dial(a) => Some(a),
            _ => None,
        }
    }
    pub fn as_neo_infobar(&self) -> Option<&NeoInfobarAction> {
        match self {
            Action::NeoInfobar(a) => Some(a),
            _ => None,
        }
    }
    fn create(id: &str, manifest_id: &str, device: &str, p: &ActionPayload) -> Action {
        let controller = p.controller.unwrap_or(Controller::Keypad);
        let context = ActionContext { id: id.into(), manifest_id: manifest_id.into(), device: device.into(), controller };
        let at = p.coordinates.unwrap_or(Coordinates { column: 0, row: 0 });
        match controller {
            Controller::Encoder => Action::Dial(DialAction { context, coordinates: at }),
            Controller::Neo => Action::NeoInfobar(NeoInfobarAction { context, coordinates: at }),
            Controller::Keypad => Action::Key(KeyAction { context, coordinates: p.coordinates.filter(|_| !p.is_in_multi_action), in_multi_action: p.is_in_multi_action }),
        }
    }
}

impl Deref for Action {
    type Target = ActionContext;
    fn deref(&self) -> &ActionContext {
        match self {
            Action::Key(a) => a,
            Action::Dial(a) => a,
            Action::NeoInfobar(a) => a,
        }
    }
}

/// Keep the store and the settings cache; returns the action an event is about.
pub(crate) fn receive(event: &Event) -> Option<Action> {
    let legacy = settings::use_legacy_settings_behavior();
    match event {
        Event::WillAppear { action, context, device, payload } => {
            let a = Action::create(context, action, device, payload);
            store().lock().unwrap().insert(context.clone(), a.clone());
            if !legacy {
                settings_cache().lock().unwrap().insert(context.clone(), payload.settings.clone());
            }
            Some(a)
        }
        Event::WillDisappear { context, .. } => {
            settings_cache().lock().unwrap().remove(context);
            store().lock().unwrap().remove(context)
        }
        Event::DidReceiveSettings { context, payload, .. } => {
            if !legacy {
                settings_cache().lock().unwrap().insert(context.clone(), payload.settings.clone());
            }
            get_action_by_id(context)
        }
        other => other.context().and_then(get_action_by_id),
    }
}

/// The placed action with this id.
pub fn get_action_by_id(id: &str) -> Option<Action> {
    store().lock().unwrap().get(id).cloned()
}

/// Every placed action of this plugin.
pub fn all() -> Vec<Action> {
    store().lock().unwrap().values().cloned().collect()
}

/// A listener for one kind of event, built from the dispatch with `pick`.
fn on<E: 'static>(pick: impl Fn(&Dispatch) -> Option<E> + Send + Sync + 'static, listener: impl Fn(E) + Send + Sync + 'static) -> Disposable {
    connection().listen(move |d| {
        if let Some(e) = pick(d) {
            listener(e);
        }
    })
}

macro_rules! action_listeners {
    ($($(#[$m:meta])* $name:ident($event:ident, $ty:ty) => $pattern:pat, $payload:ident, $cast:expr;)*) => {$(
        $(#[$m])*
        pub fn $name(listener: impl Fn($ty) + Send + Sync + 'static) -> Disposable {
            on(
                |d| match &d.event {
                    $pattern => {
                        let cast: fn(&Action) -> Option<_> = $cast;
                        Some($event { action: cast(d.action.as_ref()?)?, payload: $payload.clone() })
                    }
                    _ => None,
                },
                listener,
            )
        }
    )*};
}

action_listeners! {
    on_will_appear(ActionEvent, WillAppearEvent) => Event::WillAppear { payload, .. }, payload, |a| Some(a.clone());
    on_key_down(ActionEvent, KeyDownEvent) => Event::KeyDown { payload, .. }, payload, |a| a.as_key().cloned();
    on_key_up(ActionEvent, KeyUpEvent) => Event::KeyUp { payload, .. }, payload, |a| a.as_key().cloned();
    on_dial_down(ActionEvent, DialDownEvent) => Event::DialDown { payload, .. }, payload, |a| a.as_dial().cloned();
    on_dial_up(ActionEvent, DialUpEvent) => Event::DialUp { payload, .. }, payload, |a| a.as_dial().cloned();
    on_dial_rotate(ActionEvent, DialRotateEvent) => Event::DialRotate { payload, .. }, payload, |a| a.as_dial().cloned();
    on_touch_tap(ActionEvent, TouchTapEvent) => Event::TouchTap { payload, .. }, payload, |a| a.as_dial().cloned();
    on_title_parameters_did_change(ActionEvent, TitleParametersDidChangeEvent) => Event::TitleParametersDidChange { payload, .. }, payload, |a| Some(a.clone());
    /// Resources the app sent on its own, not as an answer to `get_resources`.
    on_did_receive_resources(ActionEvent, DidReceiveResourcesEvent) => Event::DidReceiveResources { id: None, payload, .. }, payload, |a| Some(a.clone());
}

pub fn on_will_disappear(listener: impl Fn(WillDisappearEvent) + Send + Sync + 'static) -> Disposable {
    on(
        |d| match &d.event {
            Event::WillDisappear { action, context, device, payload } => {
                let context = ActionContext { id: context.clone(), manifest_id: action.clone(), device: device.clone(), controller: payload.controller.unwrap_or(Controller::Keypad) };
                Some(ActionEvent { action: context, payload: payload.clone() })
            }
            _ => None,
        },
        listener,
    )
}

/// One action of the plugin, named by its UUID in `manifest.json`; override the events it cares
/// about. One value handles every key and dial the action is placed on.
#[allow(unused_variables)]
pub trait SingletonAction: Send + Sync + 'static {
    /// The action's `UUID` in `manifest.json`.
    fn manifest_id(&self) -> &str;

    /// This action's placed keys and dials.
    fn actions(&self) -> Vec<Action> {
        all().into_iter().filter(|a| a.manifest_id() == self.manifest_id()).collect()
    }

    fn on_dial_down(&self, ev: DialDownEvent) {}
    fn on_dial_rotate(&self, ev: DialRotateEvent) {}
    fn on_dial_up(&self, ev: DialUpEvent) {}
    fn on_did_receive_resources(&self, ev: DidReceiveResourcesEvent) {}
    fn on_did_receive_settings(&self, ev: DidReceiveSettingsEvent) {}
    fn on_key_down(&self, ev: KeyDownEvent) {}
    fn on_key_up(&self, ev: KeyUpEvent) {}
    fn on_property_inspector_did_appear(&self, ev: PropertyInspectorDidAppearEvent) {}
    fn on_property_inspector_did_disappear(&self, ev: PropertyInspectorDidDisappearEvent) {}
    fn on_send_to_plugin(&self, ev: SendToPluginEvent) {}
    fn on_title_parameters_did_change(&self, ev: TitleParametersDidChangeEvent) {}
    fn on_touch_tap(&self, ev: TouchTapEvent) {}
    fn on_will_appear(&self, ev: WillAppearEvent) {}
    fn on_will_disappear(&self, ev: WillDisappearEvent) {}
}

/// Route events to `action`. Its UUID must be in `manifest.json`. Call before `connect()`.
pub fn register_action(action: impl SingletonAction) -> Result {
    let action = Arc::new(action);
    let uuid = action.manifest_id().to_string();
    if uuid.is_empty() {
        return Err(Error::msg("The action's manifestId cannot be undefined."));
    }
    if let Some(m) = manifest()? {
        if !m["Actions"].as_array().is_some_and(|all| all.iter().any(|a| a["UUID"] == uuid.as_str())) {
            return Err(Error::msg(format!("The action's manifestId was not found within the manifest: {uuid}")));
        }
    }
    macro_rules! route {
        ($register:path, $method:ident, $of:expr) => {{
            let (action, uuid) = (action.clone(), uuid.clone());
            $register(move |ev| {
                let of: fn(&_) -> &str = $of;
                if of(&ev) == uuid {
                    action.$method(ev);
                }
            });
        }};
    }
    route!(on_dial_down, on_dial_down, |e: &DialDownEvent| e.action.manifest_id());
    route!(on_dial_up, on_dial_up, |e: &DialUpEvent| e.action.manifest_id());
    route!(on_dial_rotate, on_dial_rotate, |e: &DialRotateEvent| e.action.manifest_id());
    route!(ui::on_send_to_plugin, on_send_to_plugin, |e: &SendToPluginEvent| e.action.manifest_id());
    route!(on_did_receive_resources, on_did_receive_resources, |e: &DidReceiveResourcesEvent| e.action.manifest_id());
    route!(settings::on_did_receive_settings, on_did_receive_settings, |e: &DidReceiveSettingsEvent| e.action.manifest_id());
    route!(on_key_down, on_key_down, |e: &KeyDownEvent| e.action.manifest_id());
    route!(on_key_up, on_key_up, |e: &KeyUpEvent| e.action.manifest_id());
    route!(ui::on_did_appear, on_property_inspector_did_appear, |e: &PropertyInspectorDidAppearEvent| e.action.manifest_id());
    route!(ui::on_did_disappear, on_property_inspector_did_disappear, |e: &PropertyInspectorDidDisappearEvent| e.action.manifest_id());
    route!(on_title_parameters_did_change, on_title_parameters_did_change, |e: &TitleParametersDidChangeEvent| e.action.manifest_id());
    route!(on_touch_tap, on_touch_tap, |e: &TouchTapEvent| e.action.manifest_id());
    route!(on_will_appear, on_will_appear, |e: &WillAppearEvent| e.action.manifest_id());
    route!(on_will_disappear, on_will_disappear, |e: &WillDisappearEvent| e.action.manifest_id());
    Ok(())
}
