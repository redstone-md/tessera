// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Fixed content to place on a surface, typically to open a popup.
//! Widget: `label`. With `action`, and `arg` where the action takes one, a
//! click does that instead; `look = "dock"` makes it as large as a button
//! of the dock, to stand beside those.

use gpui::{
    AppContext, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Render,
    SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::actions::Actions;
use crate::i18n::Language;
use crate::module::{Module, WidgetRegistry};
use crate::motion::Interaction;
use crate::theme::Theme;
use crate::ui::{icon, logo, pill, state_layer};

/// What `icon` says to show the mark of Tessera for an icon.
const LOGO: &str = "tessera";

/// The size of an icon that stands beside those of the dock, which fill
/// less of their picture, in parts of theirs.
const BESIDE_DOCK: f32 = 0.84;

pub struct LabelModule;

impl Module for LabelModule {
    fn name(&self) -> &'static str {
        "label"
    }

    fn register(&self, widgets: &mut WidgetRegistry) -> anyhow::Result<()> {
        widgets.register("label", |context, cx| {
            let docked = match context.text("look") {
                None | Some("pill") => false,
                Some("dock") => true,
                Some(other) => {
                    report!("`look` must be `pill` or `dock`, `{other}` is taken as `pill`");
                    false
                }
            };
            let action = context.text("action").map(str::to_owned);
            let label = Label {
                icon: context.text("icon").map(SharedString::new),
                // The words of the layouts are among the translated ones.
                text: { context.text("text") }
                    .map(|text| SharedString::new(Language::of(cx).said(text))),
                docked,
                action: action.map(|name| (name, context.text("arg").map(str::to_owned))),
                interaction: Interaction::new(&cx.global::<Theme>().motion),
            };
            cx.new(|_| label).into()
        })
    }
}

/// An icon, a text, or both.
struct Label {
    /// A character of the theme's icon font, or `tessera` for its mark.
    icon: Option<SharedString>,
    text: Option<SharedString>,
    /// Whether it is as large as a button of the dock.
    docked: bool,
    /// What a click does, by name, and with what.
    action: Option<(String, Option<String>)>,
    interaction: Interaction,
}

impl Render for Label {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let glyph_size = match self.docked {
            true => theme.dock.icon_size * BESIDE_DOCK,
            false => theme.typography.icon_size,
        };
        let face = match self.docked {
            true => pill(&theme)
                .size(theme.dock.item_size)
                .px(px(0.))
                .justify_center(),
            false => pill(&theme),
        };
        let face = face
            .font_weight(FontWeight::MEDIUM)
            .children(self.icon.clone().map(|glyph| match glyph.as_ref() {
                LOGO => logo(glyph_size, theme.colors.primary),
                _ => icon(&theme, glyph).text_size(glyph_size),
            }))
            .children(self.text.clone());
        let Some((action, arg)) = self.action.clone() else {
            return div().child(face).into_any_element();
        };
        let ground = theme.on_bar(theme.colors.surface_container);
        let button = face
            .id("label")
            .bg(state_layer(&theme, ground, self.interaction.state(window)))
            .on_click(move |_, _, cx| Actions::run(&action, arg.as_deref(), cx));
        Interaction::track(button, cx, |this: &mut Self| Some(&mut this.interaction))
            .into_any_element()
    }
}
