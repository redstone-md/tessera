// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Cards that decorate the desktop: the time in dots (`dot-clock`), the
//! phase of the moon (`moon`), pictures of the user as instant photographs
//! (`photos`) or as a collage (`mood-board`), and a line for the day
//! (`line-of-the-day`); the time in glowing tubes (`nixie-clock`), and what
//! plays as a record that turns (`vinyl`).

mod album;
mod board;
mod dot_clock;
mod line;
mod moon;
mod nixie;
mod photos;
mod polaroid;
mod vinyl;

use gpui::AppContext;

use crate::module::{Module, WidgetRegistry};

pub struct DecorModule;

impl Module for DecorModule {
    fn name(&self) -> &'static str {
        "decor"
    }

    fn register(&self, widgets: &mut WidgetRegistry) -> anyhow::Result<()> {
        widgets.register_panel("dot-clock", |context, cx| {
            let clock = dot_clock::DotClock::of(context);
            cx.new(|cx| clock.follow(cx)).into()
        })?;
        widgets.register_panel("moon", |context, cx| {
            let south = context.flag("south").unwrap_or(false);
            cx.new(|cx| moon::MoonCard::new(south, cx)).into()
        })?;
        widgets.register_panel("photos", |context, cx| {
            let album = album::Album::of(context);
            cx.new(|cx| photos::Photos::new(album, cx)).into()
        })?;
        widgets.register_panel("mood-board", |context, cx| {
            let album = album::Album::of(context);
            cx.new(|cx| board::MoodBoard::new(album, cx)).into()
        })?;
        widgets.register_panel("nixie-clock", |context, cx| {
            let height = context.number("height").unwrap_or(108.);
            let seconds = context.flag("seconds").unwrap_or(false);
            cx.new(|cx| nixie::NixieClock::new(height as f32, seconds, cx))
                .into()
        })?;
        widgets.register_panel("vinyl", |_, cx| cx.new(vinyl::Vinyl::new).into())?;
        widgets.register_panel("line-of-the-day", |context, cx| {
            let own = context.texts("lines").unwrap_or_default();
            cx.new(|cx| line::LineOfTheDay::new(own, cx)).into()
        })
    }
}
