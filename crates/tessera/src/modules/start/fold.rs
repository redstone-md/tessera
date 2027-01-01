// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The one button the power buttons come out of, as the Start menu of
//! Windows has one: with `folded = true` on the widget `power`.

use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, Pixels,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use super::{POWER_BUTTON, Power};
use crate::motion::{Interaction, Spring};
use crate::theme::{Motion, Theme};
use crate::ui::{icon, state_layer};

/// How far toward the button the others are when they start to come out.
pub const FOLD_TRAVEL: Pixels = px(24.);

const ICON_POWER: &str = "\u{e7e8}";
const ICON_FOLD: &str = "\u{e711}";

/// How far the buttons are out, and the pointer on the button.
pub struct Fold {
    pub open: Spring,
    interaction: Interaction,
}

impl Fold {
    pub fn new(motion: &Motion) -> Self {
        Self {
            open: Spring::new(motion.spatial_fast, 0.),
            interaction: Interaction::new(motion),
        }
    }
}

impl Power {
    /// The button, where the layout folds the others.
    pub fn render_fold(
        &mut self,
        theme: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let fold = self.fold.as_mut()?;
        let out = fold.open.target() > 0.5;
        let ground = theme.colors.surface_container;
        let button = div()
            .id("power-fold")
            .flex_none()
            .size(POWER_BUTTON)
            .flex()
            .items_center()
            .justify_center()
            .rounded(theme.shape.small)
            .bg(state_layer(theme, ground, fold.interaction.state(window)))
            .child(icon(theme, if out { ICON_FOLD } else { ICON_POWER }))
            .on_click(cx.listener(move |this, _, _, cx| {
                if let Some(fold) = &mut this.fold {
                    fold.open.animate_to(if out { 0. } else { 1. });
                }
                this.arm(None, cx);
            }));
        let button = Interaction::track(button, cx, |this: &mut Self| {
            Some(&mut this.fold.as_mut()?.interaction)
        });
        Some(button.into_any_element())
    }
}
