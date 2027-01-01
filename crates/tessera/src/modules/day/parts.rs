// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What the widgets about the days have in common.

use chrono::{Local, NaiveDate};
use gpui::{
    AnyElement, App, AppContext, Context, Div, Entity, Hsla, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, Window, div,
};

use crate::field::TextField;
use crate::i18n::Language;
use crate::shell::Shell;
use crate::theme::Theme;
use crate::ui::{STRONG, one_line, round_button};

pub const ICON_ADD: &str = "\u{e710}";
pub const ICON_LESS: &str = "\u{e738}";
pub const ICON_REMOVE: &str = "\u{e711}";
pub const ICON_EDIT: &str = "\u{e70f}";
pub const ICON_CHECK: &str = "\u{e73e}";

/// The popup in which habits, notes and the rest are written down: a card
/// of the desktop does not take the keyboard.
pub const EDITOR: &str = "my-day";

pub fn today() -> NaiveDate {
    Local::now().date_naive()
}

/// The top of a card: what it is, and a pencil that opens the editor.
pub fn head(theme: &Theme, title: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(theme.spacing.small)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .font_weight(STRONG)
                .child(one_line(title)),
        )
        .child(pencil(theme, EDITOR))
}

/// A button that opens `popup`.
pub fn pencil(theme: &Theme, popup: &'static str) -> AnyElement {
    round_button("edit", theme, ICON_EDIT, theme.colors.on_surface_variant)
        .on_click(move |_, _, cx| open(popup, cx))
        .into_any_element()
}

/// Opens `popup` once the click that asks for it is over: the window it
/// was made in cannot be read before.
pub fn open(popup: &'static str, cx: &mut App) {
    cx.defer(move |cx| Shell::toggle_popup(popup, cx));
}

/// What a card says while there is nothing to show.
pub fn empty(theme: &Theme, cx: &App, text: &'static str) -> Div {
    div()
        .text_color(theme.colors.on_surface_variant)
        .child(Language::of(cx).say(text))
}

/// The colors that tell several things of one kind apart.
pub fn tints(theme: &Theme) -> [Hsla; 3] {
    let colors = theme.colors;
    [colors.primary, colors.tertiary, colors.on_surface_variant]
}

/// A field that says `placeholder`.
pub fn field<V: 'static>(placeholder: &'static str, cx: &mut Context<V>) -> Entity<TextField> {
    let placeholder = Language::of(cx).say(placeholder);
    cx.new(|cx| TextField::new(placeholder.into(), cx))
}

/// What is written in `field`, which is emptied.
pub fn take(field: &Entity<TextField>, cx: &mut App) -> String {
    field.update(cx, |field, cx| {
        let text = field.text();
        field.clear(cx);
        text
    })
}

/// Gives the keys to `field` the first time the view is drawn.
pub fn focus_once(done: &mut bool, field: &Entity<TextField>, window: &mut Window, cx: &App) {
    if !*done {
        *done = true;
        field.read(cx).focus(window);
    }
}
