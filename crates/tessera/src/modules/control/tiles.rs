// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Tiles of the control center that are no radio and no light: focus, the
//! dark look of Windows, and one that does any action of Tessera.

use std::time::Duration;

use gpui::{App, AppContext, Context, Entity, SharedString, Subscription};

use crate::actions::Actions;
use crate::banners::Banners;
use crate::i18n::Language;
use crate::module::{WidgetContext, WidgetRegistry};
use crate::modules::quick::{Face, Reading, Source, TileView, on_or_off, register_tile};
use crate::notifications_store::NotificationStore;
use crate::platform::{light_mode, set_light_mode};
use crate::ui::TileFace;

const ICON_FOCUS: &str = "\u{e708}";
const ICON_LOOK: &str = "\u{f08c}";

/// Do not disturb.
struct FocusTile;

impl Face for FocusTile {
    type Model = ();

    fn model(&self, cx: &mut App) -> Entity<()> {
        cx.new(|_| ())
    }

    fn follow(_: &Entity<()>, cx: &mut Context<TileView<Self>>) -> Subscription {
        Subscription::join(
            cx.observe_global::<NotificationStore>(|_, cx| cx.notify()),
            cx.observe_global::<Banners>(|_, cx| cx.notify()),
        )
    }

    fn face(&self, _: &(), language: Language, cx: &App) -> TileFace {
        let on = Banners::hush(cx).is_some();
        TileFace {
            glyph: ICON_FOCUS.into(),
            title: language.say("Focus").into(),
            note: on_or_off(on, language).into(),
            lit: on,
            usable: true,
        }
    }

    fn click(&self, _: &Entity<()>, cx: &mut App) {
        Banners::focus(None, cx);
    }
}

/// Whether Windows is light; `None` where it does not tell.
struct Look;

impl Source for Look {
    type State = Option<bool>;

    const INTERVAL: Duration = Duration::from_secs(3);

    fn read() -> Option<bool> {
        light_mode()
    }
}

/// The dark look of Windows.
struct DarkTile;

impl Face for DarkTile {
    type Model = Reading<Look>;

    fn model(&self, cx: &mut App) -> Entity<Reading<Look>> {
        Reading::shared(cx)
    }

    fn follow(model: &Entity<Self::Model>, cx: &mut Context<TileView<Self>>) -> Subscription {
        Reading::follow(model, cx)
    }

    fn face(&self, model: &Self::Model, language: Language, _: &App) -> TileFace {
        let light = model.state().copied().flatten();
        TileFace {
            glyph: ICON_LOOK.into(),
            title: language.say("Dark mode").into(),
            note: on_or_off(light == Some(false), language).into(),
            lit: light == Some(false),
            usable: light.is_some(),
        }
    }

    fn click(&self, model: &Entity<Self::Model>, cx: &mut App) {
        model.update(cx, |reading, cx| {
            let Some(light) = reading.state().copied().flatten() else {
                return;
            };
            let change = move || set_light_mode(!light).map_err(|error| error.to_string());
            reading.change(Some(Some(!light)), change, |(), _| (), cx);
        });
    }
}

/// Does the action `action` with `arg`, as a key does.
struct ActionTile {
    glyph: SharedString,
    name: SharedString,
    action: String,
    arg: Option<String>,
}

impl ActionTile {
    fn of(context: &WidgetContext) -> Self {
        let text = |key: &str| context.text(key).unwrap_or_default().to_owned();
        Self {
            glyph: text("icon").into(),
            name: text("name").into(),
            action: text("action"),
            arg: context.text("arg").map(str::to_owned),
        }
    }
}

impl Face for ActionTile {
    type Model = ();

    fn model(&self, cx: &mut App) -> Entity<()> {
        cx.new(|_| ())
    }

    fn follow(model: &Entity<()>, cx: &mut Context<TileView<Self>>) -> Subscription {
        cx.observe(model, |_, _, _| ())
    }

    fn face(&self, (): &(), language: Language, cx: &App) -> TileFace {
        let usable = { cx.try_global::<Actions>() }
            .is_some_and(|actions| actions.check(&self.action, self.arg.as_deref()).is_ok());
        TileFace {
            glyph: self.glyph.clone(),
            title: language.said(&self.name).into(),
            note: SharedString::default(),
            lit: false,
            usable,
        }
    }

    fn click(&self, _: &Entity<()>, cx: &mut App) {
        Actions::run(&self.action, self.arg.as_deref(), cx);
    }
}

pub fn register(widgets: &mut WidgetRegistry) -> anyhow::Result<()> {
    register_tile(widgets, "focus-tile", |_| FocusTile)?;
    register_tile(widgets, "dark-tile", |_| DarkTile)?;
    register_tile(widgets, "action-tile", ActionTile::of)
}
