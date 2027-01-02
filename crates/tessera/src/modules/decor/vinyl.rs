// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The widget `vinyl`: what plays as a record beside its sleeve, which
//! turns while it does, with the arm on it.

use std::f32::consts::TAU;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, AsyncApp, Bounds, Context, Entity, Hsla, IntoElement, ObjectFit, ParentElement,
    PathBuilder, Pixels, Render, StatefulInteractiveElement, Styled, StyledImage, Subscription,
    Task, WeakEntity, Window, canvas, div, fill, hsla, img, point, px, size,
};

use crate::i18n::Language;
use crate::module::WidgetContext;
use crate::modules::media::{ICON_NOTE, Player};
use crate::motion::{Spring, mix};
use crate::platform::MediaCommand;
use crate::theme::Theme;
use crate::ui::{STRONG, Transport, icon, one_line, round_button, transport};

/// The sides of the sleeve, and how far the record is out of it while
/// nothing plays and while something does, in parts of them.
const SLEEVE: f64 = 128.;
const SLEEVE_RANGE: (f64, f64) = (80., 320.);
const IN: f32 = 0.16;
const OUT: f32 = 0.56;

/// A record goes round in two seconds unless the layout says, a little
/// slower than a real one.
const TURN: f64 = 2.;
const TURN_RANGE: (f64, f64) = (1., 20.);
/// How often it is drawn while it turns.
const FRAME: Duration = Duration::from_millis(50);

/// The grooves drawn, and the angles the light lies on them at.
const GROOVES: usize = 6;
const LIGHTS: [f32; 2] = [0.11, 0.61];
const LIGHT: f32 = 0.05;

pub(super) struct Vinyl {
    player: Entity<Player>,
    /// The side of the sleeve, and the seconds of a turn.
    side: f32,
    turn: f32,
    /// How far the record is out of its sleeve.
    out: Spring,
    /// Since when it turns, and how far it had got before, in turns.
    since: Option<Instant>,
    turned: f32,
    turning: Option<Task<()>>,
    _changes: Subscription,
}

impl Vinyl {
    pub(super) fn new(context: &WidgetContext, cx: &mut Context<Self>) -> Self {
        let number = |key: &str, built_in: f64, (least, most): (f64, f64)| {
            context.number(key).unwrap_or(built_in).clamp(least, most) as f32
        };
        let player = Player::shared(cx);
        let mut this = Self {
            _changes: cx.observe(&player, |this: &mut Self, _, cx| this.follow(cx)),
            player,
            side: number("size", SLEEVE, SLEEVE_RANGE),
            turn: number("turn", TURN, TURN_RANGE),
            out: Spring::new(cx.global::<Theme>().motion.spatial, IN),
            since: None,
            turned: 0.,
            turning: None,
        };
        this.follow(cx);
        this
    }

    fn follow(&mut self, cx: &mut Context<Self>) {
        let plays = { self.player.read(cx).now.as_ref() }.is_some_and(|now| now.playing);
        if plays != self.since.is_some() {
            self.turned = self.angle();
            self.since = plays.then(Instant::now);
            self.out.animate_to(if plays { OUT } else { IN });
            self.turning = plays.then(|| {
                cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                    loop {
                        cx.background_executor().timer(FRAME).await;
                        if this.update(cx, |_, cx| cx.notify()).is_err() {
                            break;
                        }
                    }
                })
            });
        }
        cx.notify();
    }

    /// How far it has turned, from 0 to 1.
    fn angle(&self) -> f32 {
        let since = { self.since }.map_or(0., |since| since.elapsed().as_secs_f32() / self.turn);
        (self.turned + since).fract()
    }

    fn sleeve(&self, theme: &Theme, cx: &Context<Self>) -> AnyElement {
        let frame = div()
            .absolute()
            .top_0()
            .left_0()
            .size(px(self.side))
            .rounded(theme.shape.small)
            .overflow_hidden()
            .shadow_md()
            .flex()
            .items_center()
            .justify_center()
            .bg(theme.colors.surface_container_highest)
            .text_color(theme.colors.on_surface_variant);
        match self.player.read(cx).cover.clone() {
            Some(cover) => frame.child(
                img(cover)
                    .size_full()
                    .rounded(theme.shape.small)
                    .object_fit(ObjectFit::Cover),
            ),
            None => frame.child(icon(theme, ICON_NOTE)),
        }
        .into_any_element()
    }
}

/// Paints the record in `bounds`, turned by `angle`, with a label of
/// `color`.
fn paint(bounds: Bounds<Pixels>, angle: f32, color: Hsla, window: &mut Window) {
    let middle = bounds.center();
    let radius = bounds.size.width / 2.;
    let mut disc = |share: f32, color: Hsla| {
        let radius = radius * share;
        let corner = middle - point(radius, radius);
        let disc = Bounds::new(corner, size(radius * 2., radius * 2.));
        window.paint_quad(fill(disc, color).corner_radii(radius));
    };
    let black = hsla(0., 0., 0.06, 1.);
    disc(1., black);
    for groove in 0..GROOVES {
        let share = 0.94 - groove as f32 * 0.085;
        disc(share, hsla(0., 0., 0.14, 1.));
        disc(share - 0.012, black);
    }
    let at = |turn: f32, share: f32| {
        let (sine, cosine) = (turn * TAU).sin_cos();
        point(
            middle.x + radius * share * sine,
            middle.y - radius * share * cosine,
        )
    };
    // The light stays where it is while the record turns under it.
    for light in LIGHTS {
        let mut path = PathBuilder::fill();
        path.move_to(middle);
        path.line_to(at(light - LIGHT, 0.96));
        path.line_to(at(light, 0.97));
        path.line_to(at(light + LIGHT, 0.96));
        path.close();
        if let Ok(path) = path.build() {
            window.paint_path(path, gpui::white().opacity(0.09));
        }
    }
    let mut disc = |(at, share): (gpui::Point<Pixels>, f32), color: Hsla| {
        let radius = radius * share;
        let disc = Bounds::new(at - point(radius, radius), size(radius * 2., radius * 2.));
        window.paint_quad(fill(disc, color).corner_radii(radius));
    };
    disc((middle, 0.38), color);
    // The marks on the label are what is seen to turn.
    let ink = mix(color, black, 0.5);
    for (mark, wide) in [(0., 0.05), (0.04, 0.035), (0.08, 0.035), (0.5, 0.05)] {
        disc((at(angle + mark, 0.27), wide), ink);
    }
    disc((middle, 0.05), black);
}

impl Render for Vinyl {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let (colors, language) = (theme.colors, Language::of(cx));
        let out = self.out.value(window);
        let (angle, label) = (self.angle(), colors.primary);
        let record = canvas(
            |_, _, _| {},
            move |bounds, (), window, _| paint(bounds, angle, label, window),
        );
        let inset = self.side * 0.03;
        let record = div()
            .absolute()
            .top(px(inset))
            .left(px(self.side * out))
            .size(px(self.side - inset * 2.))
            .child(record.size_full());
        let now = self.player.read(cx).now.clone();
        let (title, artist, plays) = match &now {
            Some(now) => (now.title.clone(), now.artist.clone(), now.playing),
            None => (
                language.say("Nothing is playing").to_owned(),
                String::new(),
                false,
            ),
        };
        let button = |id: &'static str, sign, command: MediaCommand| {
            round_button(id, &theme, "", colors.on_surface)
                .child(transport(sign, px(14.), colors.on_surface))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.player
                        .update(cx, |player, cx| player.send(command, cx));
                }))
        };
        let toggle = if plays {
            Transport::Pause
        } else {
            Transport::Play
        };
        let buttons = now.is_some().then(|| {
            div()
                .flex()
                .gap(theme.spacing.small)
                .child(button(
                    "vinyl-previous",
                    Transport::Previous,
                    MediaCommand::Previous,
                ))
                .child(button("vinyl-toggle", toggle, MediaCommand::Toggle))
                .child(button("vinyl-next", Transport::Next, MediaCommand::Next))
        });
        div()
            .size_full()
            .flex()
            .items_center()
            .gap(theme.spacing.medium)
            .child(
                div()
                    .relative()
                    .flex_none()
                    .w(px(self.side * (OUT + 0.96)))
                    .h(px(self.side))
                    .child(record)
                    .child(self.sleeve(&theme, cx)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(theme.spacing.small)
                    .child(div().font_weight(STRONG).line_clamp(2).child(title))
                    .child(
                        div()
                            .text_color(colors.on_surface_variant)
                            .child(one_line(artist)),
                    )
                    .children(buttons),
            )
    }
}
