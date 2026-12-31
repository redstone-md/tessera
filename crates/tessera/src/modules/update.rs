// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The `update` widget: nothing until [`Releases`] knows a release newer
//! than the one running, then its name; a click installs it and starts it.
//! `[update]` of the configuration says when releases are looked for.

use gpui::{
    AppContext, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Render,
    StatefulInteractiveElement, Styled, Subscription, Window, div,
};

use crate::i18n::Language;
use crate::module::{Module, WidgetRegistry};
use crate::motion::{Interaction, Spring};
use crate::releases::{After, Releases, Stage};
use crate::theme::Theme;
use crate::ui::{absent, icon, pill, state_layer};

const ICON_UPDATE: &str = "\u{e896}";

/// How much of itself the widget shows while the program is fetched.
const BUSY_OPACITY: f32 = 0.6;

/// What the widget itself was asked before `[update]` was there.
const MOVED: [&str; 4] = ["repository", "hours", "previews", "install"];

pub struct UpdateModule;

impl Module for UpdateModule {
    fn name(&self) -> &'static str {
        "update"
    }

    fn register(&self, widgets: &mut WidgetRegistry) -> anyhow::Result<()> {
        widgets.register("update", |context, cx| {
            for key in MOVED {
                if context.options.contains_key(key) {
                    report!("`{key}` of the widget `update` does nothing; it is set in `[update]`");
                }
            }
            cx.new(Update::new).into()
        })
    }
}

/// The newer release, as a button.
struct Update {
    interaction: Interaction,
    /// 0 without a newer release, 1 once one is shown.
    shown: Spring,
    /// 1 while the program of the release is fetched.
    busy: Spring,
    _releases: Subscription,
}

impl Update {
    fn new(cx: &mut Context<Self>) -> Self {
        let motion = cx.global::<Theme>().motion;
        Self {
            interaction: Interaction::new(&motion),
            shown: Spring::new(motion.effects, 0.),
            busy: Spring::new(motion.effects, 0.),
            _releases: cx.observe_global::<Releases>(|_, cx| cx.notify()),
        }
    }
}

impl Render for Update {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let stage = Releases::stage(cx);
        let said = match &stage {
            Stage::Found(release) | Stage::Failed(release, _) => release.clone(),
            Stage::Fetching(_) => language.say("Updating").to_owned(),
            Stage::Ready(_) => language.say("Restart to update").to_owned(),
            Stage::Unknown | Stage::Checking | Stage::Current | Stage::Unread(_) => {
                return absent().into_any_element();
            }
        };
        self.shown.animate_to(1.);
        let fetching = matches!(stage, Stage::Fetching(_));
        self.busy.animate_to(if fetching { 1. } else { 0. });
        let shown = self.shown.value(window).clamp(0., 1.);
        let state = self.interaction.state(window);
        let busy = self.busy.value(window).clamp(0., 1.);
        let button = pill(&theme)
            .id("update")
            .opacity(shown * (1. - (1. - BUSY_OPACITY) * busy))
            .bg(state_layer(&theme, theme.colors.secondary_container, state))
            .text_color(theme.colors.on_surface)
            .on_click(move |_, _, cx| match stage {
                // What failed once is left to the user, on the page.
                Stage::Failed(..) => Releases::open_page(cx),
                _ => Releases::install(After::Restart, cx),
            })
            .child(icon(&theme, ICON_UPDATE))
            .child(div().font_weight(FontWeight::MEDIUM).child(said));
        Interaction::track(button, cx, |this: &mut Self| Some(&mut this.interaction))
            .into_any_element()
    }
}
