//! What the view reads of the settings, and where they are kept.

use std::pin::Pin;

use cxx_qt::{CxxQtType, Threading};
use hearth_kit_ui::confirm::ConfirmButton;
use tracing::warn;

use super::{BrowserRust, Describe, Described, number};
use crate::bridge::browser::ffi::{Browser, Setting as ViewSetting, Size as ViewSize};
use crate::jellyfin::{Server, Session};
use crate::pictures::Kind;
use crate::preferences::{Change, Size};
use crate::settings::{Setting, Value};
use crate::tracks::Taste;

impl BrowserRust {
    /// Keeps what the viewer likes from one run to the next.
    pub(super) fn write_preferences(&mut self) {
        let viewer = self.viewer().to_owned();
        if let Some(preferences) = &mut self.preferences
            && let Err(error) = preferences.keep(&viewer, self.kept.clone())
        {
            warn!(%error, "the preferences are not kept");
        }
    }

    /// Follows what the server knows of the taste of the viewer.
    pub(super) fn renew_preferences(&mut self) {
        let on_server = &self.browse.library().viewer.taste;
        self.browse.settings.preferences = self.kept.preferences(on_server);
    }

    fn describe_value(&self, value: &Value) -> Described {
        let mut described = Described::default();
        match value {
            Value::Original => described.put("original", &true),
            Value::NoSubtitles => {}
            Value::Language(language) => {
                let name = self.browse.settings.names().name(language);
                described.put_text("language", &name);
            }
            Value::Size(size) => {
                described.put("size", &view_size(*size).repr);
                described.put("scale", &size.scale());
            }
            Value::GoesOn(goes_on) => described.put("goesOn", goes_on),
            Value::Nobody => described.put("nobody", &true),
            Value::Companion(name) => described.put_text("person", name),
            Value::SomeoneElse => described.put("someoneElse", &true),
            Value::ConfirmButton(button) => {
                let is_printed = *button == ConfirmButton::Printed;
                described.put("printed", &is_printed);
            }
            Value::Drives(may_read) => described.put("allowed", may_read),
            Value::Updates => described.put("updates", &true),
            Value::MobileData(is_allowed) => described.put("mobileData", is_allowed),
        }
        described
    }
}

impl Browser {
    pub fn viewer(&self) -> Described {
        let state = self.rust();
        let viewer = &state.browse.library().viewer;
        let picture = viewer.picture.as_ref();
        let picture = picture.map(|version| state.address(Kind::Viewer, &viewer.id, version));
        let mut described = Described::default();
        described.put_text("name", &viewer.name);
        described.put_text_if("picture", picture.as_deref());
        described
    }

    pub fn console_language(&self) -> cxx_qt_lib::QString {
        let settings = &self.rust().browse.settings;
        let name = settings.console().map(|it| settings.names().name(it));
        name.unwrap_or_default().into()
    }

    pub fn setting(&self) -> i32 {
        number(self.rust().browse.settings.row())
    }

    pub fn setting_count(&self) -> i32 {
        number(self.rust().browse.settings.all().len())
    }

    pub fn setting_at(&self, row: i32) -> Described {
        let state = self.rust();
        let setting = usize::try_from(row)
            .ok()
            .and_then(|row| state.browse.settings.all().get(row).copied());
        setting.map_or_else(Described::default, |setting| {
            let value = state.browse.settings.value(setting);
            let mut described = state.describe_value(&value);
            described.put("setting", &view_setting(setting).repr);
            described
        })
    }

    pub fn listing(&self) -> bool {
        self.rust().browse.settings.values().is_some()
    }

    pub fn value(&self) -> i32 {
        let values = self.rust().browse.settings.values();
        values.map_or(-1, |list| number(list.row))
    }

    pub fn value_count(&self) -> i32 {
        let values = self.rust().browse.settings.values();
        values.map_or(0, |list| number(list.values.len()))
    }

    pub fn close_values(&self) -> i32 {
        let values = self.rust().browse.settings.values();
        values.map_or(0, |list| number(list.close))
    }

    pub fn value_at(&self, row: i32) -> Described {
        let state = self.rust();
        let settings = &state.browse.settings;
        let value = settings.values().and_then(|list| {
            let value = list.values.get(usize::try_from(row).ok()?)?;
            Some((value, *value == settings.value(list.setting)))
        });
        value.map_or_else(Described::default, |(value, is_current)| {
            let mut described = state.describe_value(value);
            described.put("current", &is_current);
            described
        })
    }

    /// Keeps the preferences that the viewer has just changed.
    pub(super) fn keep_preferences(mut self: Pin<&mut Self>) {
        let mut state = self.as_mut().rust_mut();
        let preferences = state.browse.settings.preferences.clone();
        let on_server = state.browse.library().viewer.taste.clone();
        state.kept.choose(preferences, &on_server);
        state.write_preferences();
        self.as_mut().renew();
        self.tell_taste();
    }

    /// Tells the server what it does not know of the taste of the viewer.
    pub(super) fn tell_taste(self: Pin<&mut Self>) {
        let state = self.rust();
        let changes = state.kept.untold();
        if changes.is_empty() {
            return;
        }
        let Some(account) = state.account.clone() else {
            return;
        };
        let console = state.browse.settings.console().cloned();
        let viewer = self.qt_thread();
        state.teller.run(move || {
            let told = Server::of(&account).prefer(&account.session, &changes, console.as_ref());
            match told {
                Ok(on_server) => {
                    // Nothing to show once the window has closed.
                    let _ = viewer.queue(move |browser| {
                        browser.told(&account.session, &changes, on_server);
                    });
                }
                Err(error) => warn!(%error, "the server does not know what the viewer likes"),
            }
        });
    }

    fn told(mut self: Pin<&mut Self>, viewer: &Session, changes: &[Change], on_server: Taste) {
        let mut state = self.as_mut().rust_mut();
        if state.account.as_ref().map(|account| &account.session) != Some(viewer) {
            return;
        }
        state.kept.told(changes, &on_server);
        state.write_preferences();
        state.on_server.viewer.taste = on_server;
        self.as_mut().show();
        self.keep();
        self.ask();
    }
}

fn view_setting(setting: Setting) -> ViewSetting {
    match setting {
        Setting::Voices => ViewSetting::Voices,
        Setting::Subtitles => ViewSetting::Subtitles,
        Setting::SubtitlesSize => ViewSetting::SubtitlesSize,
        Setting::NextEpisode => ViewSetting::NextEpisode,
        Setting::Companion => ViewSetting::Companion,
        Setting::ConfirmButton => ViewSetting::ConfirmButton,
        Setting::Drives => ViewSetting::Drives,
        Setting::Updates => ViewSetting::Updates,
        Setting::MobileData => ViewSetting::MobileData,
    }
}

fn view_size(size: Size) -> ViewSize {
    match size {
        Size::Small => ViewSize::Small,
        Size::Medium => ViewSize::Medium,
        Size::Large => ViewSize::Large,
    }
}
