// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The bar over the foot of a pane while items are chosen in it: how many
//! they are, and what is done with files most.

use std::time::Duration;

use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Task, Window, div, prelude::FluentBuilder, px,
};

use super::super::view::tool_button;
use super::{FolderPane, ICON_BIN, ICON_CLOSE, ICON_COPY, ICON_CUT, ICON_RENAME};
use crate::i18n::Language;
use crate::motion::Spring;
use crate::theme::Theme;
use crate::ui::{InstantStates, icon, one_line, tooltip};

/// Measures of the bar, in logical pixels: how high it is, how far it
/// keeps from the foot of the pane, and how far below its place it starts.
const HEIGHT: f32 = 52.;
const LIFT: f32 = 16.;
const RISE: f32 = 12.;

/// The room a list leaves below its last row for the bar.
pub(super) const ROOM: f32 = HEIGHT + LIFT * 2.;

/// The least width of a pane in which the buttons of the bar are named.
const NAMED_FROM: f32 = 780.;

/// How long after a press the bar comes: longer than between the clicks
/// of a double click, as the second would otherwise land on the bar where
/// it comes up under the pointer.
const DELAY: Duration = Duration::from_millis(500);

/// Whether the bar is up, and how far it has come.
pub(super) struct ChoiceBar {
    up: bool,
    waiting: Option<Task<()>>,
    shown: Spring,
}

impl ChoiceBar {
    pub(super) fn new(cx: &gpui::App) -> Self {
        Self {
            up: false,
            waiting: None,
            shown: Spring::new(cx.global::<Theme>().motion.effects, 0.),
        }
    }

    /// Has a bar that is not up yet wait anew, as after another press.
    pub(super) fn hold(&mut self) {
        if !self.up {
            self.waiting = None;
        }
    }

    fn put_away(&mut self) {
        self.up = false;
        self.waiting = None;
        self.shown.jump_to(0.);
    }
}

/// What a button of the bar does.
type Deed = fn(&mut FolderPane, &mut Window, &mut Context<FolderPane>);

/// The buttons of the bar: the glyph, the name and the deed of each.
const DEEDS: [(&str, &str, Deed); 4] = [
    (ICON_COPY, "Copy", |pane, _, _| pane.put_on_clipboard(false)),
    (ICON_CUT, "Cut", |pane, _, _| pane.put_on_clipboard(true)),
    (ICON_RENAME, "Rename", FolderPane::rename_chosen),
    (ICON_BIN, "Delete", |pane, _, cx| pane.delete(false, cx)),
];

impl FolderPane {
    /// The bar, where items are chosen. The Recycle Bin has one of its
    /// own, and a name being written is not to be covered.
    pub(super) fn render_choice(
        &mut self,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let busy = self.rename.is_some() || self.batch.is_some();
        if self.selection.chosen.is_empty() || busy || self.in_bin() {
            self.choice_bar.put_away();
            return None;
        }
        if !self.choice_bar.up {
            if self.choice_bar.waiting.is_none() {
                self.choice_bar.waiting = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(DELAY).await;
                    this.update(cx, |this, cx| {
                        this.choice_bar.up = true;
                        this.choice_bar.shown.animate_to(1.);
                        cx.notify();
                    })
                    .ok();
                }));
            }
            return None;
        }
        let shown = self.choice_bar.shown.value(window);
        let language = Language::of(cx);
        let named = self.width.get() >= NAMED_FROM;
        let (count, bytes) = self.choice_text(language);
        let color = theme.colors.on_surface;
        let buttons = DEEDS.into_iter().map(|(glyph, name, deed)| {
            let name = language.say(name);
            div()
                .id(name)
                .h(px(36.))
                .flex_none()
                .px(theme.spacing.medium)
                .flex()
                .items_center()
                .gap(theme.spacing.small)
                .rounded(theme.shape.full)
                .cursor_pointer()
                .instant_states(gpui::transparent_black(), color)
                .child(icon(theme, glyph))
                .map(|button| match named {
                    true => button.child(name),
                    false => button.tooltip(tooltip(name.into())),
                })
                .on_click(cx.listener(move |this, _, window, cx| deed(this, window, cx)))
        });
        let bar = div()
            .id("files-choice")
            .debug_selector(|| "files-choice".to_owned())
            .occlude()
            .h(px(HEIGHT))
            .min_w_0()
            .flex()
            .items_center()
            .pl(px(20.))
            .pr(theme.spacing.small)
            .rounded(theme.shape.full)
            .bg(theme.colors.surface_container_highest)
            .shadow_lg()
            .text_size(theme.typography.label_size)
            .text_color(color)
            .child(
                div()
                    .min_w_0()
                    .flex()
                    .gap(theme.spacing.small)
                    .pr(theme.spacing.small)
                    .child(one_line(count))
                    .child(
                        div()
                            .flex_none()
                            .text_color(theme.colors.on_surface_variant)
                            .child(bytes),
                    ),
            )
            .children(buttons)
            .child(
                tool_button(theme, "files-choice-end", ICON_CLOSE, true)
                    .rounded(theme.shape.full)
                    .tooltip(tooltip(language.say("Clear the selection").into()))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.selection.clear();
                        cx.notify();
                    })),
            );
        Some(
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom(px(LIFT - RISE * (1. - shown)))
                .px(theme.spacing.medium)
                .flex()
                .justify_center()
                .opacity(shown)
                .child(bar)
                .into_any_element(),
        )
    }
}
