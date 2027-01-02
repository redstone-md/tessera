// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The action `look`, which goes through the [looks](crate::looks), and the
//! widget `looks`, a strip of their pictures to choose from.

use std::sync::Arc;

use gpui::{
    AppContext, Context, Image, InteractiveElement, IntoElement, ObjectFit, ParentElement, Render,
    StatefulInteractiveElement, Styled, StyledImage, Window, div, img, px,
};

use crate::actions::{Action, Actions};
use crate::i18n::Language;
use crate::looks::{self, LOOKS, Wanted};
use crate::module::{Module, WidgetRegistry};
use crate::shell::Shell;
use crate::theme::Theme;
use crate::ui::{STRONG, chip, one_line};

/// How large a picture of the strip is.
const WIDE: f32 = 108.;
const HIGH: f32 = 66.;

pub struct LooksModule;

impl Module for LooksModule {
    fn name(&self) -> &'static str {
        "looks"
    }

    fn register(&self, widgets: &mut WidgetRegistry) -> anyhow::Result<()> {
        widgets.register_panel("looks", |_, cx| {
            let pictures = looks::small_pictures();
            cx.new(|_| Strip { pictures }).into()
        })
    }

    fn actions(&self, actions: &mut Actions) -> anyhow::Result<()> {
        let look = Action::new(|arg, cx| {
            if let Some(wanted) = Wanted::named(arg) {
                looks::show(wanted, cx);
            }
        })
        .checking(|arg| match Wanted::named(arg) {
            Some(_) => Ok(()),
            None => Err(format!(
                "`look` takes `next`, `previous`, `random`, `own` or a look: `{}`",
                LOOKS.map(|look| look.id).join("`, `")
            )),
        });
        actions.register("look", look)
    }
}

struct Strip {
    pictures: Vec<Arc<Image>>,
}

impl Render for Strip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let (colors, language) = (theme.colors, Language::of(cx));
        let now = looks::current(Shell::config(cx));
        let tiles = { self.pictures.iter().enumerate() }.map(|(index, picture)| {
            let chosen = now == Some(index);
            let picture = img(picture.clone())
                .size_full()
                .rounded(theme.shape.medium)
                .object_fit(ObjectFit::Cover);
            div()
                .id(("look", index))
                .w(px(WIDE))
                .flex_none()
                .flex()
                .flex_col()
                .gap(theme.spacing.tiny)
                .cursor_pointer()
                .on_click(move |_, _, cx| looks::show(Wanted::This(index), cx))
                .child(
                    div()
                        .h(px(HIGH))
                        .p(px(2.))
                        .rounded(theme.shape.medium + px(2.))
                        .border_2()
                        .border_color(match chosen {
                            true => colors.primary,
                            false => gpui::transparent_black(),
                        })
                        .child(picture),
                )
                .child(
                    div()
                        .text_center()
                        .text_size(theme.typography.label_medium())
                        .text_color(colors.on_surface_variant)
                        .child(one_line(language.say(LOOKS[index].name))),
                )
        });
        let own = now.is_some().then(|| {
            chip("look-own", &theme, language.say("Your own"), false)
                .on_click(|_, _, cx| looks::show(Wanted::Own, cx))
        });
        let head = div()
            .flex()
            .items_center()
            .gap(theme.spacing.small)
            .child(
                div()
                    .flex_1()
                    .font_weight(STRONG)
                    .child(language.say("Looks")),
            )
            .children(own)
            .child(
                chip("look-random", &theme, language.say("Random"), false)
                    .on_click(|_, _, cx| looks::show(Wanted::Random, cx)),
            );
        div()
            .w_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap(theme.spacing.small)
            .child(head)
            .child(
                div()
                    .id("looks")
                    .flex()
                    .gap(theme.spacing.small)
                    .overflow_x_scroll()
                    .children(tiles),
            )
    }
}
