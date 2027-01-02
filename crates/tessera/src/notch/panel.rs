// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The widget `notch-panel`: a row of tabs over the widgets of the one
//! that is chosen.

use gpui::{
    AnyView, Context, ElementId, Entity, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, Render, StatefulInteractiveElement, Styled, Subscription, Window, div, px,
};

use super::home::tiles;
use super::{Notch, NotchTab};
use crate::clipboard::ClipHistory;
use crate::i18n::Language;
use crate::module::WidgetRegistry;
use crate::modules::call::Calls;
use crate::modules::media::Player;
use crate::modules::timer::Timer;
use crate::platform::DisplayKey;
use crate::popup::Popups;
use crate::theme::Theme;
use crate::ui::{InstantStates, arriving, icon};

pub(super) struct NotchPanel {
    display: Option<DisplayKey>,
    tabs: Vec<NotchTab>,
    lyrics: bool,
    shown: Option<NotchTab>,
    widgets: Vec<AnyView>,
    /// Counts the tabs shown so far, so that each slides in anew.
    opened: usize,
    /// How far beside its place what is on the tab starts: on the side
    /// the tab is further along to.
    side: f32,
    _changes: [Subscription; 3],
}

const NAME_SLIDE: f32 = 8.;

/// That distance, in logical pixels.
const SLIDE: f32 = 32.;

impl NotchPanel {
    pub(super) fn new(display: Option<DisplayKey>, cx: &mut Context<Self>) -> Self {
        // The popup is not in front yet, so the clipboard still sees the
        // window to paste into.
        ClipHistory::aim(cx);
        let config = Notch::config(cx);
        let (player, timer) = (Player::shared(cx), Timer::shared(cx));
        let mut this = Self {
            display,
            tabs: config.tabs,
            lyrics: config.lyrics,
            shown: None,
            widgets: Vec::new(),
            opened: 0,
            side: 0.,
            // The tiles of `home` say what plays and what is left.
            _changes: [
                cx.observe(&player, Self::go_on),
                cx.observe(&timer, Self::go_on),
                cx.observe_global::<Notch>(|this, cx| {
                    if cx.global::<Notch>().asked.is_some()
                        && let Some(tab) = cx.default_global::<Notch>().asked.take()
                        && this.tabs.contains(&tab)
                    {
                        this.show(tab, cx);
                    }
                }),
            ],
        };
        if let Some(first) = this.first(cx) {
            this.show(first, cx);
        }
        this
    }

    fn go_on<T>(&mut self, _: Entity<T>, cx: &mut Context<Self>) {
        if self.shown == Some(NotchTab::Home) {
            cx.notify();
        }
    }

    /// The tab shown as the panel opens: the one asked for, that of what
    /// goes on, or the one shown last.
    fn first(&self, cx: &mut Context<Self>) -> Option<NotchTab> {
        let calls = !Calls::shared(cx).read(cx).apps.is_empty();
        let timer = Timer::shared(cx).read(cx).left().is_some();
        let music = { Player::shared(cx).read(cx).now.as_ref() }.is_some_and(|now| now.playing);
        let asked = cx.default_global::<Notch>().asked.take();
        let last = cx.global::<Notch>().shown;
        if let Some(asked) = asked {
            return Some(asked);
        }
        [
            calls.then_some(NotchTab::Call),
            timer.then_some(NotchTab::Timer),
            music.then_some(NotchTab::Music),
            last,
            self.tabs.first().copied(),
        ]
        .into_iter()
        .flatten()
        .find(|tab| self.tabs.contains(tab))
    }

    pub(super) fn show(&mut self, tab: NotchTab, cx: &mut Context<Self>) {
        if self.shown == Some(tab) {
            return;
        }
        let place = |tab| self.tabs.iter().position(|other| *other == tab);
        if let Some(before) = self.shown {
            self.side = if place(tab) > place(before) {
                SLIDE
            } else {
                -SLIDE
            };
        }
        self.opened += 1;
        self.shown = Some(tab);
        cx.default_global::<Notch>().shown = Some(tab);
        let widgets = tab.widgets(self.lyrics);
        self.widgets = { widgets.iter() }
            .filter_map(|spec| WidgetRegistry::build(spec, self.display, cx))
            .collect();
        cx.notify();
    }

    /// Ctrl+Tab goes to the next tab and with Shift to the one before;
    /// Escape closes the panel.
    fn key_down(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let keys = event.keystroke.modifiers;
        match event.keystroke.key.as_str() {
            "escape" => cx.defer(Popups::close),
            "tab" if keys.control => {
                let count = self.tabs.len();
                let at = { self.tabs.iter() }.position(|&tab| Some(tab) == self.shown);
                let step = if keys.shift {
                    count.saturating_sub(1)
                } else {
                    1
                };
                if let Some(at) = at {
                    self.show(self.tabs[(at + step) % count], cx);
                }
                cx.stop_propagation();
            }
            _ => {}
        }
    }
}

impl Render for NotchPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let (colors, language) = (theme.colors, Language::of(cx));
        let home = (self.shown == Some(NotchTab::Home)).then(|| tiles(&self.tabs, &theme, cx));
        let tabs = self.tabs.iter().enumerate().map(|(index, &tab)| {
            let lit = self.shown == Some(tab);
            let (ground, color) = match lit {
                true => (colors.secondary_container, colors.on_surface),
                false => (gpui::transparent_black(), colors.on_surface_variant),
            };
            let name = lit.then(|| {
                let name = div().child(language.say(tab.title()));
                arriving(("notch-tab-name", index), name).from(-NAME_SLIDE, 0.)
            });
            div()
                .id(("notch-tab", index))
                .h(px(30.))
                .px(px(10.))
                .flex()
                .items_center()
                .gap(theme.spacing.small)
                .rounded(theme.shape.full)
                .bg(ground)
                .text_color(color)
                .text_size(theme.typography.label_medium())
                .instant_states(ground, color)
                .on_click(cx.listener(move |this, _, _, cx| this.show(tab, cx)))
                .child(icon(&theme, tab.glyph()))
                .children(name)
        });
        let none = self
            .tabs
            .is_empty()
            .then(|| language.say("Every tab is switched off"));
        let widgets = { self.widgets.iter().enumerate() }.map(|(index, widget)| {
            let id =
                ElementId::NamedInteger("notch-widget".into(), (self.opened << 8 | index) as u64);
            arriving(id, widget.clone())
                .after(index)
                .from(self.side, 0.)
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(theme.spacing.medium)
            .on_key_down(cx.listener(|this, event, _, cx| this.key_down(event, cx)))
            .child(
                div()
                    .flex_none()
                    .flex()
                    .justify_center()
                    .gap(theme.spacing.tiny)
                    .children(tabs),
            )
            .children(none)
            .child(
                div()
                    .id("notch-content")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(theme.spacing.medium)
                    .children(home)
                    .children(widgets),
            )
    }
}
