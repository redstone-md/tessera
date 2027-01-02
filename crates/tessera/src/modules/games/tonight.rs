// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The widget `play-tonight`: the covers go by like the reels of a slot
//! machine, slower and slower, until one game stands in the middle.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gpui::{
    AnyElement, AsyncApp, Context, IntoElement, ObjectFit, ParentElement, Render,
    StatefulInteractiveElement, Styled, StyledImage, WeakEntity, Window, div, img, px,
};

use super::{Library, UPRIGHT, play};
use crate::games::Game;
use crate::i18n::Language;
use crate::looks::by_lot;
use crate::pictures::Pictures;
use crate::theme::Theme;
use crate::ui::{STRONG, chip, one_line};

/// How wide the cover in the middle is, and one beside it in parts of it.
const WIDE: f32 = 96.;
const BESIDE: f32 = 0.78;
/// How many covers stand on each side of it.
const SIDES: usize = 1;

/// How many games go by, and how long the first and the last of them stay.
const STEPS: usize = 18;
const QUICK: f32 = 0.05;
const SLOW: f32 = 0.34;

/// How long the game at `step` of a draw stays.
fn stay(step: usize) -> Duration {
    let share = step as f32 / (STEPS - 1) as f32;
    Duration::from_secs_f32(QUICK + (SLOW - QUICK) * share * share * share)
}

pub(super) struct PlayTonight {
    library: Library,
    /// The game in the middle.
    at: usize,
    drawing: bool,
}

fn library_of(this: &mut PlayTonight) -> &mut Library {
    &mut this.library
}

fn covers_of(this: &mut PlayTonight) -> &mut Pictures {
    &mut this.library.covers
}

impl PlayTonight {
    pub(super) fn new(except: Vec<String>, cx: &mut Context<Self>) -> Self {
        Self {
            library: Library::read(except, library_of, cx),
            at: 0,
            drawing: false,
        }
    }

    fn count(&self) -> usize {
        self.library.games.as_ref().map_or(0, Vec::len)
    }

    fn draw(&mut self, cx: &mut Context<Self>) {
        let count = self.count();
        if self.drawing || count < 2 {
            return;
        }
        self.drawing = true;
        // Where the draw begins decides where it ends.
        let chosen = by_lot(count, Some(self.at));
        self.at = (chosen + count - STEPS % count) % count;
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            for step in 0..STEPS {
                cx.background_executor().timer(stay(step)).await;
                let went = this.update(cx, |this, cx| {
                    this.at = (this.at + 1) % this.count().max(1);
                    this.drawing = step + 1 < STEPS;
                    cx.notify();
                });
                if went.is_err() {
                    return;
                }
            }
        })
        .detach();
        cx.notify();
    }

    fn cover(&mut self, game: &Game, wide: f32, cx: &mut Context<Self>) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let cover = self.library.cover(game, covers_of, cx);
        let named = cover.is_none().then(|| {
            let name = div().p(theme.spacing.small).child(game.name.clone());
            name.text_size(theme.typography.label_medium())
        });
        let middle = wide >= WIDE;
        let frame = div()
            .w(px(wide))
            .h(px(wide * UPRIGHT))
            .flex_none()
            .overflow_hidden()
            .rounded(theme.shape.medium)
            .bg(theme.colors.surface_container_highest)
            .border_2()
            .border_color(match middle {
                true => theme.colors.primary,
                false => gpui::transparent_black(),
            })
            .opacity(if middle { 1. } else { 0.55 });
        frame
            .children(cover.map(|cover| {
                let cover = img(cover).size_full().object_fit(ObjectFit::Cover);
                cover.rounded(theme.shape.small)
            }))
            .children(named)
            .into_any_element()
    }

    fn foot(&self, game: &Game, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let language = Language::of(cx);
        let now = { SystemTime::now().duration_since(UNIX_EPOCH) }.unwrap_or_default();
        let played = match game.days_ago(now.as_secs()) {
            None => language.say("Not played yet").to_owned(),
            Some(0) => language.say("Played today").to_owned(),
            Some(days) => format!("{}: {days}", language.say("Days since you played it")),
        };
        let chosen = game.clone();
        let names = div()
            .flex_1()
            .min_w_0()
            .child(div().font_weight(STRONG).child(one_line(game.name.clone())))
            .child(
                div()
                    .text_size(theme.typography.label_medium())
                    .text_color(theme.colors.on_surface_variant)
                    .child(one_line(played)),
            );
        div()
            .flex()
            .items_center()
            .gap(theme.spacing.small)
            .child(names)
            .child(
                chip("draw-game", theme, language.say("Spin"), false)
                    .on_click(cx.listener(|this, _, _, cx| this.draw(cx))),
            )
            .child(
                chip("play-game", theme, language.say("Play"), true)
                    .on_click(move |_, _, cx| play(&chosen, cx)),
            )
            .into_any_element()
    }
}

impl Render for PlayTonight {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let games = self.library.games.clone().unwrap_or_default();
        let count = games.len();
        let at = self.at;
        // With few games one would stand on both sides of itself.
        let sides = SIDES.min(count.saturating_sub(1) / 2);
        let reel: Vec<_> = { 0..(sides * 2 + 1).min(count) }
            .map(|place| {
                let game = &games[(at + count + place - sides) % count];
                let wide = if place == sides { WIDE } else { WIDE * BESIDE };
                self.cover(game, wide, cx)
            })
            .collect();
        let foot = { games.get(at) }.map(|game| self.foot(game, &theme, cx));
        div()
            .size_full()
            .flex()
            .flex_col()
            .justify_center()
            .gap(theme.spacing.medium)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(theme.spacing.medium)
                    .children(reel),
            )
            .children(foot)
            .children(self.library.nothing(&theme, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_draw_gets_slower_and_is_over_in_a_few_seconds() {
        assert!({ 1..STEPS }.all(|step| stay(step) >= stay(step - 1)));
        let whole: Duration = { 0..STEPS }.map(stay).sum();
        assert!((2. ..4.).contains(&whole.as_secs_f32()), "{whole:?}");
    }
}
