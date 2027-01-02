// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! How the pill is drawn.

use chrono::Local;
use gpui::{
    AnyElement, App, Context, InteractiveElement, IntoElement, MouseButton, ParentElement, Render,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use super::Pill;
use crate::i18n::Language;
use crate::modules::timer::written;
use crate::notch::config::NotchConfig;
use crate::notch::face::{Face, PADDING, picture};
use crate::notch::form::Form;
use crate::notch::gestures::Order;
use crate::notch::{HEIGHT, Notch};
use crate::theme::Theme;
use crate::theme_scope::ThemeScope;
use crate::ui::{STRONG, one_line};

impl Pill {
    /// What the small pill shows.
    pub(super) fn face(&self, cx: &App) -> Face {
        let language = Language::of(cx);
        let player = self.player.read(cx);
        let music = { player.now.as_ref() }
            .filter(|now| now.playing && !self.is_split(cx))
            .map(|now| {
                let title = match now.title.is_empty() {
                    true => language.say("Unnamed").to_owned(),
                    false => now.title.clone(),
                };
                (player.cover.clone(), title.into())
            });
        let left = self.timer.read(cx).left();
        Face {
            left: self.left.shown(cx),
            right: self.right.shown(cx),
            music,
            titled: self.config.title,
            bars: self.loudness.clone(),
            timer: left.map(|(left, _)| written(left).into()),
            call: !self.calls.read(cx).apps.is_empty(),
            eyes: self.eyes.clone(),
            time: { language.moment(Local::now().naive_local(), "%H:%M") }.into(),
        }
    }

    /// The piece that plays now, as it is told of.
    pub(super) fn piece(&self, theme: &Theme, cx: &App) -> AnyElement {
        let player = self.player.read(cx);
        let (title, artist) = self.track.clone().unwrap_or_default();
        let names = div().flex_1().min_w_0().child(one_line(title)).child(
            div()
                .text_color(theme.colors.on_surface_variant)
                .child(one_line(artist)),
        );
        div()
            .size_full()
            .flex()
            .items_center()
            .gap(theme.spacing.medium)
            .child(picture(theme, player.cover.clone(), px(40.), px(9.)))
            .child(names)
            .children(self.loudness.clone())
            .into_any_element()
    }

    /// What is in the pill in the form it has.
    pub(super) fn content(&self, face: Face, theme: &Theme, cx: &App) -> AnyElement {
        match &self.form {
            Form::Small => face.element(theme),
            Form::Card(card) => card.clone().into_any_element(),
            Form::News(news) => {
                div()
                    .size_full()
                    .px(px(PADDING))
                    .flex()
                    .items_center()
                    .child(
                        div().flex_1().min_w_0().h_full().child(
                            { news.element(theme) }.unwrap_or_else(|| self.piece(theme, cx)),
                        ),
                    )
                    .children(self.hears(cx).then(|| self.voice.clone()))
                    .into_any_element()
            }
        }
    }
}

impl Render for Pill {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // A pointer that leaves the window moves no more over the pill, so
        // that the pill itself is not told.
        if self.hovered && !window.is_window_hovered() {
            self.hover(false, cx);
        }
        let theme = Notch::theme(cx);
        let colors = theme.colors;
        let face = self.face(cx);
        let small = (face.width(&theme, window), HEIGHT);
        let size = self.form.size(small, cx);
        let drawn = self.morph.draw(size, self.config.gap(), window);
        let width = drawn.width.min(self.morph.placed().0);
        let bubble = self.bubble((width, drawn.gap), &theme, window, cx);
        self.fit(window, cx);
        // What is in the pill keeps its size while the pill goes over it.
        let content = div()
            .absolute()
            .top_0()
            .left(px((width - size.0) / 2.))
            .w(px(size.0))
            .h(px(size.1))
            .opacity(drawn.seen)
            .child(self.content(face, &theme, cx));
        let order = |order: fn(&NotchConfig) -> &Order| {
            cx.listener(move |this, _: &gpui::MouseUpEvent, _, cx| order(&this.config).run(cx))
        };
        let (middle, right) = (
            order(|config| &config.gestures.middle_click),
            order(|config| &config.gestures.right_click),
        );
        let pill = div()
            .id("notch")
            .relative()
            .flex_none()
            .mt(px(drawn.gap))
            .w(px(width))
            .h(px(drawn.height))
            .overflow_hidden()
            .rounded_t(px(drawn.radii.0))
            .rounded_b(px(drawn.radii.1))
            .bg(colors.surface_container)
            .font_family(theme.typography.family)
            .font_weight(STRONG)
            .text_size(theme.typography.label_medium())
            .text_color(colors.on_surface)
            .cursor_pointer()
            .on_mouse_move(cx.listener(|this, _, _, cx| {
                if !this.hovered {
                    this.hover(true, cx);
                }
            }))
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                if !hovered && this.hovered {
                    this.hover(false, cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.press(cx)),
            )
            .on_click(cx.listener(|this, event, _, cx| this.click(event, cx)))
            .on_mouse_up(MouseButton::Middle, middle)
            .on_mouse_up(MouseButton::Right, right)
            .on_scroll_wheel(cx.listener(|this, event, _, cx| this.scroll(event, cx)))
            .child(content);
        let child = div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .children(bubble)
            .child(pill);
        ThemeScope {
            theme,
            child: child.into_any_element(),
        }
    }
}
