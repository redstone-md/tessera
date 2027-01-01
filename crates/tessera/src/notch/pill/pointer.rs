// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What the pointer does with the pill: resting on it, clicks, holding the
//! button and the wheel.

use std::time::Duration;

use gpui::{AppContext, AsyncApp, ClickEvent, Context, ScrollWheelEvent, WeakEntity};

use super::Pill;
use crate::notch::card::Card;
use crate::notch::config::Expand;
use crate::notch::form::Form;
use crate::notch::gestures::Order;
use crate::notch::news::News;
use crate::popup::Popups;

/// How long the pointer rests on the pill before it grows, and is away
/// before it shrinks.
const REST: Duration = Duration::from_millis(280);
const AWAY: Duration = Duration::from_millis(380);

/// How long a card stays that was asked for with the pointer elsewhere.
const ASKED: Duration = Duration::from_secs(6);

/// How long the button is held for it to count as held, and how long a
/// second click may take where two do something else than one.
const HOLD: Duration = Duration::from_millis(450);
const DOUBLE: Duration = Duration::from_millis(260);

impl Pill {
    /// Opens the card, or closes it where it is open.
    pub(in crate::notch) fn expand(&mut self, cx: &mut Context<Self>) {
        if matches!(self.form, Form::Card(_)) {
            self.turning_form = None;
            self.turn(Form::Small, cx);
            return;
        }
        self.grow(cx);
        if !self.hovered {
            self.turn_after(ASKED, cx, Self::shrink);
        }
    }

    pub(super) fn grow(&mut self, cx: &mut Context<Self>) {
        self.turning_form = None;
        let (player, loudness) = (self.player.clone(), self.loudness.clone());
        let buttons = self.config.buttons.clone();
        let card = cx.new(|cx| Card::new(player, loudness, buttons, cx));
        self.turn(Form::Card(card), cx);
    }

    /// Closes the card once the pointer has left it and its line.
    pub(super) fn shrink(&mut self, cx: &mut Context<Self>) {
        let held = matches!(&self.form, Form::Card(card) if card.read(cx).is_held());
        if held {
            self.turn_after(AWAY, cx, Self::shrink);
        } else if !self.hovered {
            self.turn(Form::Small, cx);
        }
    }

    pub(super) fn hover(&mut self, hovered: bool, cx: &mut Context<Self>) {
        self.hovered = hovered;
        if self.talking {
            return;
        }
        let grown = matches!(self.form, Form::Card(_));
        match hovered {
            true if grown => self.turning_form = None,
            true if self.config.expand == Expand::Hover => {
                self.turn_after(REST, cx, |this, cx| {
                    if this.hovered && !Popups::is_open(cx) {
                        this.grow(cx);
                    } else {
                        this.turn(Form::Small, cx);
                    }
                });
            }
            // News goes by itself.
            false if grown => self.turn_after(AWAY, cx, Self::shrink),
            false if matches!(self.form, Form::Small) => self.turning_form = None,
            _ => {}
        }
    }

    /// The button goes down: held for a moment it does what holding does.
    pub(super) fn press(&mut self, cx: &mut Context<Self>) {
        self.was_held = false;
        if self.config.gestures.hold.is_empty() {
            return;
        }
        self.pressing = Some(
            cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                cx.background_executor().timer(HOLD).await;
                this.update(cx, |this, cx| {
                    this.was_held = true;
                    this.config.gestures.hold.run(cx);
                })
                .ok();
            }),
        );
    }

    /// Does what one click or two do. Where two do something, one waits
    /// for the other.
    pub(super) fn click(&mut self, event: &ClickEvent, cx: &mut Context<Self>) {
        self.pressing = None;
        if std::mem::take(&mut self.was_held) {
            return;
        }
        if self.talking || matches!(self.form, Form::News(News::Talk { .. })) {
            Order::of("notch assistant").run(cx);
            return;
        }
        let gestures = &self.config.gestures;
        if gestures.double_click.is_empty() {
            gestures.click.run(cx);
        } else if event.click_count() > 1 {
            gestures.double_click.run(cx);
        } else {
            self.pressing = Some(cx.spawn(
                async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                    cx.background_executor().timer(DOUBLE).await;
                    this.update(cx, |this, cx| this.config.gestures.click.run(cx))
                        .ok();
                },
            ));
        }
    }

    pub(super) fn scroll(&mut self, event: &ScrollWheelEvent, cx: &mut Context<Self>) {
        let (order, times) = self.wheel.orders(event, &self.config.gestures);
        for _ in 0..times {
            order.run(cx);
        }
    }
}
