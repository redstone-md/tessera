// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What the cards of the marketplace are put together from.

use gpui::{
    AnyElement, IntoElement, ObjectFit, ParentElement, Pixels, SharedString, Styled, StyledImage,
    div, img, prelude::FluentBuilder, px,
};

use crate::extension::registry::Installed;
use crate::i18n::Language;
use crate::icons::Icon;
use crate::theme::Theme;
use crate::ui::{STRONG, one_line};

/// The round field with the first letter of an offer.
const BADGE_SIZE: Pixels = px(36.);

/// How high the picture of a theme, a wallpaper or an icon pack is drawn.
const BANNER_HEIGHT: Pixels = px(168.);

/// The ground every card stands on, as wide as its column.
pub(super) fn ground(theme: &Theme) -> gpui::Div {
    div()
        .min_w_0()
        .p(theme.spacing.medium)
        .flex()
        .flex_col()
        .gap(theme.spacing.small)
        .rounded(theme.card_radius())
        .bg(theme.colors.surface_container_high)
}

/// A quiet line of a card.
pub(super) fn caption(text: impl Into<SharedString>, theme: &Theme) -> gpui::Div {
    div()
        .flex_none()
        .text_size(theme.typography.label_medium())
        .text_color(theme.colors.on_surface_variant)
        .child(text.into())
}

/// The field that says that something is installed.
pub(super) fn mark(text: String, theme: &Theme) -> gpui::Div {
    div()
        .flex_none()
        .px(theme.spacing.small)
        .py(theme.spacing.tiny / 2.)
        .rounded(theme.control_radius())
        .bg(theme.colors.secondary_container)
        .text_size(theme.typography.label_medium())
        .text_color(theme.colors.primary)
        .child(SharedString::from(text))
}

/// The first letter of `name`, as it stands in for a picture.
pub(super) fn initial(name: &str) -> SharedString {
    let letter = name.chars().next().unwrap_or('?');
    letter.to_uppercase().to_string().into()
}

/// The icon of an extension, or its initial until it has come.
pub(super) fn badge(name: &str, picture: Icon, theme: &Theme) -> AnyElement {
    match picture {
        Some(picture) => img(picture)
            .size(BADGE_SIZE)
            .flex_none()
            .rounded(theme.shape.small)
            .into_any_element(),
        None => div()
            .size(BADGE_SIZE)
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(theme.shape.small)
            .bg(theme.colors.secondary_container)
            .text_color(theme.colors.primary)
            .font_weight(STRONG)
            .child(initial(name))
            .into_any_element(),
    }
}

/// The picture of an offer across its card; its place is kept until it
/// has come.
pub(super) fn banner(name: &str, picture: Icon, theme: &Theme) -> gpui::Div {
    let empty = picture.is_none();
    div()
        .w_full()
        .h(BANNER_HEIGHT)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .rounded(theme.in_card_radius())
        .bg(theme.colors.surface_container_highest)
        .text_color(theme.colors.on_surface_variant)
        .font_weight(STRONG)
        .when(empty, |banner| banner.child(initial(name)))
        .children(picture.map(|picture| {
            img(picture)
                .size_full()
                .rounded(theme.in_card_radius())
                .object_fit(ObjectFit::Cover)
        }))
}

/// The name of an offer over a line about it, `mark` at its end.
pub(super) fn head(
    badge: Option<AnyElement>,
    name: &str,
    about: Option<String>,
    mark: Option<gpui::Div>,
    theme: &Theme,
) -> gpui::Div {
    let title = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .child(
            div()
                .font_weight(STRONG)
                .text_color(theme.colors.on_surface)
                .child(one_line(name.to_owned())),
        )
        .children(about.map(|about| {
            div()
                .text_size(theme.typography.label_medium())
                .text_color(theme.colors.on_surface_variant)
                .child(one_line(about))
        }));
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(theme.spacing.small + theme.spacing.tiny)
        .children(badge)
        .child(title)
        .children(mark)
}

/// What is installed, as its mark says it.
pub(super) fn installed_text(known: &Installed, in_use: bool, language: Language) -> String {
    match (&known.version, in_use) {
        (_, true) => language.say("In use").to_owned(),
        (Some(version), false) => format!("{} {version}", language.say("Installed")),
        (None, false) => language.say("Installed by hand").to_owned(),
    }
}

/// The widgets `known` brings, as a line.
pub(super) fn widgets_line(known: &Installed, language: Language) -> Option<String> {
    (!known.widgets.is_empty()).then(|| {
        let said = language.say("Widgets for the layout:");
        format!("{said} {}", known.widget_titles(language).join(", "))
    })
}

/// The card of what is installed without a registry that offers it: its
/// name and, for an extension, its widgets.
pub(super) fn other_card(other: &Installed, theme: &Theme, language: Language) -> AnyElement {
    let badge = badge(&other.id, None, theme);
    let mark = mark(installed_text(other, false, language), theme);
    ground(theme)
        .child(head(Some(badge), &other.id, None, Some(mark), theme))
        .children(widgets_line(other, language).map(|line| caption(line, theme)))
        .into_any_element()
}
