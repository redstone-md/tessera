// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The card the pill grows into: what plays with its picture, a line to
//! go along and the buttons of a player, or the time and the date while
//! nothing does; the buttons of the configuration stand at its foot.

mod timeline;

use std::cell::Cell;
use std::rc::Rc;

use chrono::Local;
use gpui::{
    AnyElement, App, Bounds, Context, Entity, InteractiveElement, IntoElement, MouseButton,
    MouseMoveEvent, ParentElement, Pixels, Render, StatefulInteractiveElement, Styled,
    Subscription, Window, div, px,
};

use timeline::share_at;

use super::buttons::Button;
use super::face::picture;
use super::gestures::Order;
use super::loudness::Loudness;
use super::tiles;
use crate::i18n::Language;
use crate::modules::media::{
    ICON_NEXT, ICON_PAUSE, ICON_PLAY, ICON_PREVIOUS, ICON_SHUFFLE, Player,
};
use crate::platform::{MediaCommand, NowPlaying};
use crate::theme::Theme;
use crate::ui::{DISABLED_OPACITY, InstantStates, STRONG, icon, one_line};

const ICON_OUTPUT: &str = "\u{e7f5}";

const WIDTH: f32 = 372.;
const PADDING: f32 = 16.;
const COVER: f32 = 56.;
/// The room of the line with the times under it, and of the buttons.
const LINE_ROOM: f32 = 34.;
const CONTROLS: f32 = 44.;
/// The height of the time and the date.
const TIME: f32 = 52.;
const GAP: f32 = 10.;

pub(super) struct Card {
    player: Entity<Player>,
    loudness: Option<Entity<Loudness>>,
    buttons: Vec<Button>,
    /// Where the line was last drawn.
    line: Rc<Cell<Bounds<Pixels>>>,
    /// The share of the piece the line is held at.
    held: Option<f32>,
    _changes: Subscription,
}

impl Card {
    pub(super) fn new(
        player: Entity<Player>,
        loudness: Option<Entity<Loudness>>,
        buttons: Vec<Button>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            _changes: cx.observe(&player, |_, _, cx| cx.notify()),
            player,
            loudness,
            buttons,
            line: Rc::default(),
            held: None,
        }
    }

    /// How large the card is, which depends on whether something plays.
    pub(super) fn size(&self, cx: &App) -> (f32, f32) {
        let content = match self.player.read(cx).now.as_ref() {
            Some(now) => {
                let line = now.position.map_or(0., |_| LINE_ROOM + GAP);
                COVER + GAP + line + CONTROLS
            }
            None => TIME,
        };
        let foot = match self.buttons.is_empty() {
            true => 0.,
            false => GAP + tiles::ROW,
        };
        (WIDTH, content + foot + PADDING * 2.)
    }

    fn send(&self, command: MediaCommand, cx: &mut Context<Self>) {
        self.player
            .update(cx, |player, cx| player.send(command, cx));
    }

    fn control(
        &self,
        index: usize,
        glyph: &'static str,
        (size, enabled, lit): (f32, bool, bool),
        theme: &Theme,
        cx: &mut Context<Self>,
        done: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        let colors = theme.colors;
        let color = if lit {
            colors.primary
        } else {
            colors.on_surface
        };
        let button = div()
            .id(("notch-control", index))
            .size(px(CONTROLS))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .text_color(color)
            .child(icon(theme, glyph).text_size(px(size)));
        match enabled {
            true => button
                .instant_states(gpui::transparent_black(), color)
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    done(this, cx);
                })),
            false => button.opacity(DISABLED_OPACITY),
        }
        .into_any_element()
    }

    fn player(&self, now: &NowPlaying, theme: &Theme, cx: &mut Context<Self>) -> [AnyElement; 3] {
        let language = Language::of(cx);
        let title = match now.title.is_empty() {
            true => language.say("Unnamed").to_owned(),
            false => now.title.clone(),
        };
        let cover = self.player.read(cx).cover.clone();
        let names = div()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .text_size(theme.typography.label_size)
                    .child(one_line(title)),
            )
            .child(
                div()
                    .text_color(theme.colors.on_surface_variant)
                    .child(one_line(now.artist.clone())),
            );
        let head = div()
            .h(px(COVER))
            .flex_none()
            .flex()
            .items_center()
            .gap(theme.spacing.medium)
            .child(picture(theme, cover, px(COVER), px(12.)))
            .child(names)
            .children(self.loudness.clone().filter(|_| now.playing));
        let line = match now.position {
            Some(position) => self.timeline(position, now.can_seek, theme, cx),
            None => div().into_any_element(),
        };
        let toggle = if now.playing { ICON_PAUSE } else { ICON_PLAY };
        let shuffled = now.shuffle == Some(true);
        let controls = [
            self.control(
                0,
                ICON_SHUFFLE,
                (16., now.can_shuffle, shuffled),
                theme,
                cx,
                move |this, cx| this.send(MediaCommand::Shuffle(!shuffled), cx),
            ),
            self.control(
                1,
                ICON_PREVIOUS,
                (22., now.can_previous, false),
                theme,
                cx,
                |this, cx| this.send(MediaCommand::Previous, cx),
            ),
            self.control(
                2,
                toggle,
                (30., now.can_toggle, false),
                theme,
                cx,
                |this, cx| {
                    this.send(MediaCommand::Toggle, cx);
                },
            ),
            self.control(
                3,
                ICON_NEXT,
                (22., now.can_next, false),
                theme,
                cx,
                |this, cx| {
                    this.send(MediaCommand::Next, cx);
                },
            ),
            self.control(4, ICON_OUTPUT, (16., true, false), theme, cx, |_, cx| {
                Order::of("notch sound").run(cx);
            }),
        ];
        let controls = div()
            .h(px(CONTROLS))
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .children(controls);
        [head.into_any_element(), line, controls.into_any_element()]
    }

    /// The time and the date, while nothing plays.
    fn time(theme: &Theme, cx: &App) -> AnyElement {
        let (language, now) = (Language::of(cx), Local::now().naive_local());
        div()
            .h(px(TIME))
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_size(px(38.))
                    .font_weight(STRONG)
                    .child(language.moment(now, "%H:%M")),
            )
            .child(
                div()
                    .text_color(theme.colors.on_surface_variant)
                    .child(language.moment(now, "%A, %-d %B")),
            )
            .into_any_element()
    }
}

impl Render for Card {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let now = self.player.read(cx).now.clone();
        let content: Vec<AnyElement> = match &now {
            Some(now) => {
                let [head, line, controls] = self.player(now, &theme, cx);
                match now.position {
                    Some(_) => vec![head, line, controls],
                    None => vec![head, controls],
                }
            }
            None => vec![Self::time(&theme, cx)],
        };
        let foot = (!self.buttons.is_empty()).then(|| tiles::row(&self.buttons, &theme, cx));
        div()
            .id("notch-card")
            .size_full()
            .p(px(PADDING))
            .flex()
            .flex_col()
            .gap(px(GAP))
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                if this.held.is_some() {
                    this.held = Some(share_at(event.position.x, this.line.get()));
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.let_go(cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.let_go(cx)),
            )
            .children(content)
            .children(foot)
    }
}
