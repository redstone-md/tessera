// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The notifications as stacks of glass cards: one for each application,
//! the newest in front and the edges of two more behind it. A click on a
//! stack spreads it, one on a single notification opens it.

use gpui::{
    AnyElement, Context, Div, InteractiveElement, IntoElement, ParentElement, Pixels, SharedString,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};

use super::{DISMISS_GLYPH, NotificationList, age, mark};
use crate::glass;
use crate::i18n::Language;
use crate::notifications_store::{Group, NotificationStore, groups, unix_now};
use crate::theme::Theme;
use crate::ui::{STRONG, icon, one_line, outline_ring};

/// The height of a card, and the space under it.
const CARD: f32 = 78.;
const GAP: f32 = 8.;

/// How far the card behind another shows under it, how much narrower it is
/// on each side, and how many are shown.
const PEEK: f32 = 7.;
const NARROWER: f32 = 12.;
const BEHIND: usize = 2;

/// The side of the logo of the application.
const LOGO: Pixels = px(36.);

/// The side of the button that takes a card away.
const CLOSE: Pixels = px(20.);

/// How strong a card further behind is.
const FADE: [f32; BEHIND] = [0.75, 0.45];

pub(super) fn render(
    list: &mut NotificationList,
    window: &mut Window,
    cx: &mut Context<NotificationList>,
) -> AnyElement {
    let theme = *cx.global::<Theme>();
    let grouped = groups(&list.items, |item| &item.entry);
    let mut shown: Vec<AnyElement> = Vec::new();
    for group in &grouped {
        let count = { group.members.iter() }
            .filter(|&&at| !list.items[at].leaving)
            .count();
        let spread = list.unrolled_groups.contains(&group.key) && count > 1;
        if spread {
            shown.push(head(list, group, &theme, cx));
        }
        let members = match spread {
            true => group.members.as_slice(),
            // One that leaves uncovers the next, which then is the front.
            false => match { group.members.iter() }.position(|&at| !list.items[at].leaving) {
                Some(front) => &group.members[..=front],
                None => &group.members[..],
            },
        };
        let behind = match spread {
            true => 0,
            false => count.saturating_sub(1),
        };
        for &at in members {
            shown.push(slot(list, at, group, behind, &theme, window, cx));
        }
    }
    list.items
        .retain(|item| !(item.leaving && item.presence.is_settled()));
    if shown.is_empty() {
        shown.push(empty(&theme, cx));
    }
    div()
        .w_full()
        .flex_none()
        .flex()
        .flex_col()
        .children(shown)
        .into_any_element()
}

/// A plate of glass the size of what it is put in.
fn plate(theme: &Theme, radius: Pixels) -> Div {
    let plate = div().absolute().size_full().rounded(radius);
    glass::on_glass(plate, theme, radius).child(outline_ring(theme, radius))
}

/// The line over the cards of a group that is spread.
fn head(
    list: &NotificationList,
    group: &Group,
    theme: &Theme,
    cx: &mut Context<NotificationList>,
) -> AnyElement {
    let language = Language::of(cx);
    let first = &list.items[group.members[0]].entry;
    let name = match first.app.as_str() {
        "" => language.say("Unknown application").to_owned(),
        app => app.to_owned(),
    };
    let keys: Vec<u64> = { group.members.iter() }
        .map(|&at| list.items[at].entry.key)
        .collect();
    let button = |id: String, text: &'static str| {
        let radius = px(12.);
        div()
            .id(SharedString::from(id))
            .relative()
            .flex_none()
            .h(radius * 2.)
            .px(px(10.))
            .flex()
            .items_center()
            .cursor_pointer()
            .text_size(theme.typography.label_medium())
            .child(plate(theme, radius))
            .child(div().relative().child(one_line(language.say(text))))
    };
    let folded = group.key.clone();
    let fold = button(format!("fold-{}", group.key), "Show less").on_click(cx.listener(
        move |this, _, _, cx| {
            this.unrolled_groups.remove(&folded);
            cx.notify();
        },
    ));
    let clear = button(format!("clear-{}", group.key), "Clear all")
        .on_click(cx.listener(move |this, _, _, cx| this.dismiss(keys.clone(), cx)));
    div()
        .flex_none()
        .pb(px(GAP))
        .px(theme.spacing.tiny)
        .flex()
        .items_center()
        .gap(theme.spacing.small)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .font_weight(STRONG)
                .text_size(theme.typography.title_medium())
                .text_color(gpui::white())
                .child(one_line(name)),
        )
        .child(fold)
        .child(clear)
        .into_any_element()
}

/// The room of a card and of the edges of those `behind` it, as high as
/// the card has grown.
fn slot(
    list: &mut NotificationList,
    at: usize,
    group: &Group,
    behind: usize,
    theme: &Theme,
    window: &Window,
    cx: &mut Context<NotificationList>,
) -> AnyElement {
    let item = &mut list.items[at];
    let presence = item.presence.value(window).clamp(0., 1.);
    let edges = behind.min(BEHIND);
    let back = (0..edges).rev().map(|index| {
        let depth = (index + 1) as f32;
        div()
            .absolute()
            .top(px(PEEK * depth))
            .left(px(NARROWER * depth))
            .right(px(NARROWER * depth))
            .h(px(CARD))
            .opacity(FADE[index])
            .child(plate(theme, theme.shape.large))
    });
    let card = card(list, at, group, behind > 0, theme, cx);
    div()
        .relative()
        .w_full()
        .flex_none()
        .h(px((CARD + GAP + PEEK * edges as f32) * presence))
        .opacity(presence)
        .children(back)
        .child(card)
        .into_any_element()
}

/// The card of the notification at `at`, in front of others of its group
/// where `stacked`.
fn card(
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
                        .child(SharedString::from(text.to_owned())),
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

/// What stands there without a notification, or why none can be read.
fn empty(theme: &Theme, cx: &Context<NotificationList>) -> AnyElement {
    let error = { cx.try_global::<NotificationStore>() }.and_then(NotificationStore::error);
    let said = error.map_or_else(
        || Language::of(cx).say("No notifications").to_owned(),
        str::to_owned,
    );
    div()
        .relative()
        .w_full()
        .p(theme.spacing.medium)
        .text_center()
        .child(plate(theme, theme.shape.large))
        .child(div().relative().child(said))
        .into_any_element()
}
