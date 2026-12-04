//! `streamDeck.system`.

use nervedeck_contract::command::{Command, UrlPayload};
use nervedeck_contract::event::Event;

use super::{connection, requires_version, Disposable};
use crate::error::Result;
use crate::events::*;

pub fn open_url(url: &str) {
    connection().send(&Command::OpenUrl { payload: UrlPayload { url: url.into() } });
}

/// An application of the manifest's `ApplicationsToMonitor` started.
pub fn on_application_did_launch(listener: impl Fn(ApplicationDidLaunchEvent) + Send + Sync + 'static) -> Disposable {
    connection().listen(move |d| {
        if let Event::ApplicationDidLaunch { payload } = &d.event {
            listener(ApplicationEvent { application: payload.application.clone() });
        }
    })
}

pub fn on_application_did_terminate(listener: impl Fn(ApplicationDidTerminateEvent) + Send + Sync + 'static) -> Disposable {
    connection().listen(move |d| {
        if let Event::ApplicationDidTerminate { payload } = &d.event {
            listener(ApplicationEvent { application: payload.application.clone() });
        }
    })
}

/// Needs Stream Deck 6.5.
pub fn on_did_receive_deep_link(listener: impl Fn(DidReceiveDeepLinkEvent) + Send + Sync + 'static) -> Result<Disposable> {
    requires_version(6, 5, "Receiving deep-link messages")?;
    Ok(connection().listen(move |d| {
        if let Event::DidReceiveDeepLink { payload } = &d.event {
            listener(DidReceiveDeepLinkEvent { url: DeepLinkUrl::parse(&payload.url) });
        }
    }))
}

pub fn on_system_did_wake_up(listener: impl Fn(SystemDidWakeUpEvent) + Send + Sync + 'static) -> Disposable {
    connection().listen(move |d| {
        if let Event::SystemDidWakeUp {} = &d.event {
            listener(SystemDidWakeUpEvent);
        }
    })
}
