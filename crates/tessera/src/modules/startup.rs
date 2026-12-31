// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The programs that start with the session, by name, each with its icon
//! and its publisher and a switch that turns it off and on again, as Task
//! Manager does; where it is written down and what it starts are told
//! when the pointer rests on it or Tab is on its switch. Widget:
//! `startup`, made for a popup or a card, and shown under **Startup
//! apps** in the settings.

use std::collections::{HashMap, HashSet};

use gpui::{
    AnyElement, AnyView, App, AppContext, AsyncApp, Context, InteractiveElement, IntoElement,
    ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, WeakEntity, Window,
    div, px,
};

use crate::i18n::Language;
use crate::icons::{AppIcons, IconBudget};
use crate::module::{Module, WidgetRegistry};
use crate::motion::{Interaction, Spring, SpringSpec, staggered};
use crate::platform::{StartupApp, StartupEntry, StartupSource, SwitchRefusal};
use crate::startup::Startup;
use crate::theme::Theme;
use crate::ui::focus::{self, KeyboardStop, Stops};
use crate::ui::{RowMark, STRONG, list_row, one_line, switch, tooltip, tooltip_under};

/// How far below its place a row starts when the list arrives.
const ROW_TRAVEL: f32 = 10.;

/// How many icons are looked for while one frame is drawn.
const ICONS_PER_FRAME: usize = 2;

const ICON_COMMAND: &str = "\u{e756}";
const ICON_FOLDER: &str = "\u{e8b7}";
const ICON_STORE: &str = "\u{e719}";
const ICON_POLICY: &str = "\u{e72e}";

/// What the switch of an entry that a policy decides shows instead.
const FIXED: &str = "Set by policy";

pub struct StartupModule;

impl Module for StartupModule {
    fn name(&self) -> &'static str {
        "startup"
    }

    fn register(&self, widgets: &mut WidgetRegistry) -> anyhow::Result<()> {
        widgets.register_panel("startup", |_, cx| list(cx))
    }
}

/// A new list of the programs that start with the session.
pub fn list(cx: &mut App) -> AnyView {
    cx.new(StartupApps::new).into()
}

/// The icon of a program of `source` whose file has none.
fn glyph(source: StartupSource) -> &'static str {
    match source {
        StartupSource::MachinePolicy | StartupSource::UserPolicy => ICON_POLICY,
        StartupSource::CommonFolder | StartupSource::UserFolder => ICON_FOLDER,
        StartupSource::Packaged => ICON_STORE,
        StartupSource::MachineRun | StartupSource::MachineRun32 | StartupSource::UserRun => {
            ICON_COMMAND
        }
    }
}

/// What the tooltip of `entry` says: where it is written down, and what
/// it starts.
fn about(entry: &StartupEntry, language: Language) -> String {
    format!("{}\n{}", language.say(entry.source.title()), entry.command)
}

/// What the user is told when a switch did not change.
fn refusal_text(refusal: &SwitchRefusal, language: Language) -> SharedString {
    match refusal {
        SwitchRefusal::NeedsAdministrator => language
            .say("Changing this for all users needs Tessera to run as administrator.")
            .into(),
        SwitchRefusal::Fixed => language.say(FIXED).into(),
        SwitchRefusal::Failed(error) => error.clone().into(),
    }
}

/// An entry as the springs of its switch know it, whatever its place in
/// the list.
type EntryKey = (StartupSource, String);

fn key_of(entry: &StartupEntry) -> EntryKey {
    (entry.source, entry.name.clone())
}

/// The list of the programs that start with the session.
struct StartupApps {
    /// `None` until they were read.
    apps: Option<Vec<StartupApp>>,
    /// 1 for a switch that is on, by entry.
    travels: HashMap<EntryKey, Spring>,
    /// One for the switch of each entry, by its place.
    switches: Vec<Interaction>,
    /// 0 when the list arrives, 1 once it is in place.
    arrival: Spring,
    /// Why the last switch did not change.
    failure: Option<SharedString>,
    /// The places of the entries whose switch is being written.
    writing: HashSet<usize>,
    /// The icons the frame being drawn may still look for.
    icons: IconBudget,
    /// The focus of the switch of each entry, for Tab to stop at.
    stops: Stops<EntryKey>,
}

impl StartupApps {
    fn new(cx: &mut Context<Self>) -> Self {
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let read = cx.background_executor().spawn(async { StartupApp::all() });
            let apps = read.await;
            this.update(cx, |this, cx| this.take(apps, cx)).ok();
        })
        .detach();
        let motion = cx.global::<Theme>().motion;
        Self {
            apps: None,
            travels: HashMap::new(),
            switches: Vec::new(),
            arrival: Spring::new(motion.spatial, 0.),
            failure: None,
            writing: HashSet::new(),
            icons: IconBudget::new(ICONS_PER_FRAME),
            stops: Stops::default(),
        }
    }

    fn take(&mut self, apps: Vec<StartupApp>, cx: &mut Context<Self>) {
        if self.apps.as_ref() == Some(&apps) {
            return;
        }
        if self.apps.is_none() {
            self.arrival.animate_to(1.);
        }
        let motion = cx.global::<Theme>().motion;
        for app in &apps {
            self.follow(&app.entry, motion.spatial);
        }
        self.switches
            .resize_with(apps.len(), || Interaction::new(&motion));
        self.apps = Some(apps);
        cx.notify();
    }

    /// Switches the entry at `index` over, and reads that entry again
    /// after; the other switches stay usable meanwhile.
    fn flip(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.writing.contains(&index) {
            return;
        }
        let Some(entry) = { self.apps.as_mut() }
            .and_then(|apps| apps.get_mut(index))
            .map(|app| &mut app.entry)
        else {
            return;
        };
        let on = !entry.enabled;
        let wanted = entry.clone();
        entry.enabled = on;
        if let Some(travel) = self.travels.get_mut(&key_of(entry)) {
            travel.animate_to(if on { 1. } else { 0. });
        }
        self.writing.insert(index);
        self.failure = None;
        cx.notify();
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let written = cx.background_executor().spawn(async move {
                let switched = wanted.set_enabled(on);
                (switched, wanted.refreshed())
            });
            let (switched, entry) = written.await;
            this.update(cx, |this, cx| {
                this.writing.remove(&index);
                if let Err(refusal) = switched {
                    this.failure = Some(refusal_text(&refusal, Language::of(cx)));
                }
                this.replace(index, entry, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Puts `entry`, read again, in its place `index`, its switch
    /// following what it now is.
    fn replace(&mut self, index: usize, entry: StartupEntry, cx: &mut Context<Self>) {
        let Some(place) = { self.apps.as_mut() }
            .and_then(|apps| apps.get_mut(index))
            .map(|app| &mut app.entry)
        else {
            return;
        };
        if key_of(place) != key_of(&entry) {
            return;
        }
        *place = entry.clone();
        self.follow(&entry, cx.global::<Theme>().motion.spatial);
    }

    /// Has the switch of `entry` travel to where it is on or off.
    fn follow(&mut self, entry: &StartupEntry, spring: SpringSpec) {
        let on = if entry.enabled { 1. } else { 0. };
        self.travels
            .entry(key_of(entry))
            .or_insert_with(|| Spring::new(spring, on))
            .animate_to(on);
    }

    /// The row of the program at `index`, with its switch, and its icon
    /// once the budget of a frame allows it.
    fn row(
        &mut self,
        index: usize,
        app: &StartupApp,
        theme: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let language = Language::of(cx);
        let entry = &app.entry;
        let icons = cx.global::<AppIcons>();
        let known = icons.has(&app.program.path);
        let image = { self.icons.allows(known) }
            .then(|| icons.of_shortcut(&app.program))
            .flatten();
        let mark = image.map_or_else(|| RowMark::Glyph(glyph(entry.source)), RowMark::Image);
        let row = list_row(
            theme,
            mark,
            false,
            app.program.name.clone(),
            app.publisher.clone().unwrap_or_default(),
        );
        if !entry.switchable {
            let fixed = div()
                .flex_none()
                .text_color(theme.colors.on_surface_variant)
                .child(language.say(FIXED));
            return row.child(fixed).into_any_element();
        }
        let travel =
            { self.travels.get_mut(&key_of(entry)) }.map_or(0., |travel| travel.value(window));
        let state = self.switches[index].state(window);
        let focus = self.stops.of(key_of(entry), cx);
        let control = switch(theme, ("startup-switch", index), travel, state)
            .keyboard_stop(&focus, window, cx)
            .on_click(cx.listener(move |this, _, _, cx| this.flip(index, cx)));
        let control = Interaction::track(control, cx, move |this: &mut Self| {
            this.switches.get_mut(index)
        });
        row.child(control).into_any_element()
    }
}

impl Render for StartupApps {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let quiet = |text: SharedString| {
            div()
                .text_color(theme.colors.on_surface_variant)
                .child(one_line(text))
                .into_any_element()
        };
        let none = self.apps.as_ref().is_some_and(Vec::is_empty);
        let told = Startup::told(cx).filter(|_| !none);
        let mut frame = div()
            .flex_none()
            .w_full()
            .flex()
            .flex_col()
            .gap(theme.spacing.small)
            .children(told.map(|told| {
                div()
                    .text_color(theme.colors.on_surface_variant)
                    .child(language.say(told))
            }))
            .children(self.failure.clone().map(|failure| {
                div()
                    .font_weight(STRONG)
                    .text_color(theme.colors.error)
                    .child(failure)
            }));
        let Some(apps) = self.apps.clone() else {
            return frame.child(quiet(language.say("Reading…").into()));
        };
        if apps.is_empty() {
            let none = language.say("No other program starts with Windows.");
            return frame.child(quiet(none.into()));
        }
        let arrival = self.arrival.value(window).clamp(0., 1.);
        let count = apps.len();
        self.icons.renew();
        for (index, app) in apps.iter().enumerate() {
            let row = self.row(index, app, &theme, window, cx);
            let arrived = staggered(arrival, index, count);
            let about: SharedString = about(&app.entry, language).into();
            // The keyboard on its switch shows what the pointer would.
            let focused = app.entry.switchable
                && focus::ringed(&self.stops.of(key_of(&app.entry), cx), window, cx);
            frame = frame.child(
                div()
                    .id(("startup-row", index))
                    .relative()
                    .top(px(ROW_TRAVEL * (1. - arrived)))
                    .opacity(arrived)
                    .tooltip(tooltip(about.clone()))
                    .child(row)
                    .children(focused.then(|| tooltip_under(about, &theme))),
            );
        }
        // The rows that went without an icon get it in the next frames.
        if self.icons.owed() {
            window.request_animation_frame();
        }
        frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_source_is_said_in_russian() {
        let sources = [
            StartupSource::MachineRun,
            StartupSource::MachineRun32,
            StartupSource::MachinePolicy,
            StartupSource::UserRun,
            StartupSource::UserPolicy,
            StartupSource::CommonFolder,
            StartupSource::UserFolder,
            StartupSource::Packaged,
        ];
        for source in sources {
            let title = source.title();
            assert_ne!(Language::Russian.say(title), title, "`{title}`");
        }
        let administrator = refusal_text(&SwitchRefusal::NeedsAdministrator, Language::Russian);
        assert!(!administrator.is_ascii());
        assert_eq!(
            refusal_text(&SwitchRefusal::Failed("x".to_owned()), Language::Russian),
            SharedString::from("x")
        );
    }
}
