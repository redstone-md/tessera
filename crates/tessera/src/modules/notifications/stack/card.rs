// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! One card of the stacks: the logo of the application, what the
//! notification says, and a button over the corner that takes it away.

use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, Pixels, SharedString,
    StatefulInteractiveElement, Styled, div, prelude::FluentBuilder, px,
};

use super::super::{DISMISS_GLYPH, NotificationList, age, mark};
use super::{CARD, plate};
use crate::i18n::Language;
use crate::notifications_store::{Group, unix_now};
use crate::theme::Theme;
use crate::ui::{STRONG, icon, one_line};

/// The side of the logo of the application.
const LOGO: Pixels = px(36.);

/// The side of the button that takes a card away.
const CLOSE: Pixels = px(20.);

/// The card of the notification at `at`, in front of others of its group
/// where `stacked`.
pub(super) fn card(
    list: &NotificationList,
    at: usize,
    group: &Group,
    stacked: bool,
    theme: &Theme,
    cx: &mut Context<NotificationList>,
) -> AnyElement {
    let language = Language::of(cx);
    let entry = &list.items[at].entry;
    let key = entry.key;
    let colors = theme.within_panel().colors;
    let caption = theme.typography.label_medium();
    let (title, text) = match (entry.title.as_str(), entry.body.as_str()) {
        ("", body) => (entry.app.as_str(), body),
        (title, body) => (title, body),
    };
    // The card has room for two lines, and a line break would take one.
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let hovered = SharedString::from(format!("notice-{key}"));
    let keys: Vec<u64> = match stacked {
        true => { group.members.iter() }
            .map(|&at| list.items[at].entry.key)
            .collect(),
        false => vec![key],
    };
    let close = icon(theme, DISMISS_GLYPH)
        .id(("notice-close", key as usize))
        .absolute()
        .top(px(-4.))
        .left(px(-4.))
        .size(CLOSE)
        .flex()
        .items_center()
        .justify_center()
        .rounded(theme.shape.full)
        .text_size(px(9.))
        .bg(theme.colors.surface_container_highest)
        .text_color(theme.colors.on_surface)
        .cursor_pointer()
        .invisible()
        .group_hover(hovered.clone(), |close| close.visible())
        .on_click(cx.listener(move |this, _, _, cx| {
            cx.stop_propagation();
            this.dismiss(keys.clone(), cx);
        }));
    let inside = div()
        .relative()
        .size_full()
        .px(px(12.))
        .flex()
        .items_center()
        .gap(px(10.))
        .child(mark(&entry.app_id, LOGO, theme, cx))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(theme.spacing.small)
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .font_weight(STRONG)
                                .text_color(colors.on_surface)
                                .child(one_line(title.to_owned())),
                        )
                        .child(
                            div()
                                .flex_none()
                                .text_size(caption)
                                .text_color(colors.on_surface_variant)
                                .child(age(unix_now() - entry.posted, language)),
                        ),
                )
                .child(
                    div()
                        .text_size(caption)
                        .text_color(colors.on_surface)
                        .line_clamp(2)
                        .text_ellipsis()
                        .child(SharedString::from(text)),
                ),
        );
    let openable = entry.id.is_some() && !entry.app_id.is_empty();
    let spread = group.key.clone();
    div()
        .id(("notice", key as usize))
        .group(hovered)
        .absolute()
        .top_0()
        .left_0()
        .w_full()
        .h(px(CARD))
        .child(plate(theme, theme.shape.large))
        .child(inside)
        .child(close)
        .when(stacked || openable, |card| {
            card.cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| match stacked {
                    true => {
                        this.unrolled_groups.insert(spread.clone());
                        cx.notify();
                    }
                    false => this.open(key, cx),
                }))
        })
        .into_any_element()
}
