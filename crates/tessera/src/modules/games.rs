// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Widgets with the games of Steam: `games`, those played last, and
//! `play-tonight`, which draws one of them by lot.

mod shelf;
mod tonight;

use gpui::{
    App, AppContext, AsyncApp, Context, IntoElement, ParentElement, Styled, WeakEntity, div,
};

use crate::actions::Actions;
use crate::games::Game;
use crate::i18n::Language;
use crate::icons::{Icon, prepared};
use crate::module::{Module, WidgetRegistry};
use crate::pictures::Pictures;
use crate::theme::Theme;

/// The most pixels a cover has on a side.
const COVER: u32 = 360;

/// How high a cover is, in parts of its width.
const UPRIGHT: f32 = 1.5;

pub struct GamesModule;

impl Module for GamesModule {
    fn name(&self) -> &'static str {
        "games"
    }

    fn register(&self, widgets: &mut WidgetRegistry) -> anyhow::Result<()> {
        widgets.register_panel("games", |context, cx| {
            let count = context.number("count").unwrap_or(4.).clamp(1., 12.) as usize;
            let except = context.texts("except").unwrap_or_default();
            cx.new(|cx| shelf::Shelf::new(count, except, cx)).into()
        })?;
        widgets.register_panel("play-tonight", |context, cx| {
            let except = context.texts("except").unwrap_or_default();
            cx.new(|cx| tonight::PlayTonight::new(except, cx)).into()
        })
    }
}

/// The games and the covers a widget draws.
struct Library {
    /// `None` until Steam was asked.
    games: Option<Vec<Game>>,
    covers: Pictures,
}

impl Library {
    /// Reads the games aside but those called as in `except`; `of` finds
    /// the library in the view.
    fn read<V: 'static>(
        except: Vec<String>,
        of: fn(&mut V) -> &mut Self,
        cx: &mut Context<V>,
    ) -> Self {
        let reading = cx.background_executor().spawn(async move {
            let named = |game: &Game| {
                let name = game.name.to_lowercase();
                except.iter().any(|one| one.to_lowercase() == name)
            };
            { Game::all().into_iter() }
                .filter(|game| !named(game))
                .collect()
        });
        cx.spawn(async move |view: WeakEntity<V>, cx: &mut AsyncApp| {
            let games = reading.await;
            view.update(cx, |view, cx| {
                of(view).games = Some(games);
                cx.notify();
            })
            .ok();
        })
        .detach();
        Self {
            games: None,
            covers: Pictures::new(|_, image| prepared(image, COVER)),
        }
    }

    fn cover<V: 'static>(
        &mut self,
        game: &Game,
        of: fn(&mut V) -> &mut Pictures,
        cx: &mut Context<V>,
    ) -> Icon {
        self.covers.picture(game.cover.as_deref()?, of, cx)
    }

    /// What is said in place of games: nothing while they are read.
    fn nothing(&self, theme: &Theme, cx: &App) -> Option<impl IntoElement + use<>> {
        let none = self.games.as_ref()?.is_empty();
        none.then(|| {
            div()
                .w_full()
                .text_center()
                .text_color(theme.colors.on_surface_variant)
                .child(Language::of(cx).say("Steam has no games on this computer"))
        })
    }
}

fn play(game: &Game, cx: &mut App) {
    Actions::run("open", Some(&game.address()), cx);
}
