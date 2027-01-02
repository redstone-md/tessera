// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! How the rows of a declared list are drawn.

use gpui::{
    AnyElement, AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement,
    Render, SharedString, StatefulInteractiveElement, Styled, Window, div, transparent_black,
};

use super::super::{
    CHIP_HEIGHT, ICON_MORE, ICON_REMOVE, LIFTED, Lifted, SMALL_BUTTON, chip_padding, wrap,
};
use super::{CarriedRow, DeclaredList, ListRow};
use crate::field::TextField;
use crate::i18n::Language;
use crate::theme::Theme;
use crate::ui::focus::KeyboardStop;
use crate::ui::{InstantStates, icon};

const ICON_DRAG: &str = "\u{e76f}";

/// A small round button with a glyph that does something to a list.
fn list_button(
    theme: &Theme,
    id: (&'static str, usize),
    glyph: &'static str,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex_none()
        .size(SMALL_BUTTON)
        .flex()
        .items_center()
        .justify_center()
        .rounded(theme.control_radius())
        .text_color(theme.colors.on_surface_variant)
        .instant_states(gpui::transparent_black(), theme.colors.on_surface)
        .child(icon(theme, glyph).text_size(theme.typography.label_size))
}

impl Render for DeclaredList {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        if self.lifted.is_some() && !cx.has_active_drag() {
            self.lifted = None;
        }
        let mark = theme.colors.primary;
        let mut rows = Vec::new();
        for (index, row) in self.rows.iter().enumerate() {
            let title: SharedString = match row {
                ListRow::Typed { name, .. } => name.read(cx).text().into(),
                ListRow::Chosen(value) => self.called(value, language),
            };
            let carried = CarriedRow { from: index, title };
            let handle = list_button(&theme, ("list-drag", index), ICON_DRAG)
                .cursor_grab()
                .on_drag(carried, |carried: &CarriedRow, _, _, cx| {
                    let title = carried.title.clone();
                    cx.new(|_| Lifted { title })
                });
            let remove = list_button(&theme, ("list-remove", index), ICON_REMOVE)
                .keyboard_stop(&self.stops.of(("list-remove", index), cx), window, cx)
                .on_click(cx.listener(move |this, _, _, cx| this.remove(index, cx)));
            let held = { div().flex_1().min_w_0().flex() }.gap(theme.spacing.small);
            let field =
                |field: &Entity<TextField>| div().flex_1().min_w_0().flex().child(field.clone());
            let held = match row {
                ListRow::Typed { name, value } => {
                    held.child(field(name)).children(value.as_ref().map(field))
                }
                ListRow::Chosen(value) => held
                    .min_h(CHIP_HEIGHT)
                    .items_center()
                    .child(self.called(value, language)),
            };
            rows.push(
                div()
                    .id(("list-row", index))
                    .flex()
                    .items_center()
                    .gap(theme.spacing.tiny)
                    .border_t_2()
                    .border_color(transparent_black())
                    .opacity(if self.lifted == Some(index) {
                        LIFTED
                    } else {
                        1.
                    })
                    .drag_over::<CarriedRow>(move |style, _, _, _| style.border_color(mark))
                    .on_drop(cx.listener(move |this, carried: &CarriedRow, _, cx| {
                        this.land(carried.from, index, cx);
                    }))
                    .child(handle)
                    .child(held)
                    .child(remove),
            );
        }
        let count = self.rows.len();
        let offers = self.offers(&theme, language, window, cx);
        let add = div()
            .id("list-add")
            .flex()
            .items_center()
            .gap(theme.spacing.tiny)
            .text_color(theme.colors.primary)
            .cursor_pointer()
            .child(icon(&theme, ICON_MORE).text_size(theme.typography.label_size))
            .child(language.say("Add"))
            .keyboard_stop(&self.stops.of(("list-add", 0), cx), window, cx)
            .on_click(cx.listener(|this, _, window, cx| this.add(window, cx)))
            .drag_over::<CarriedRow>(move |style, _, _, _| style.text_color(mark))
            .on_drop(cx.listener(move |this, carried: &CarriedRow, _, cx| {
                this.land(carried.from, count, cx);
            }));
        div()
            .track_focus(&self.focus)
            .flex()
            .flex_col()
            .gap(theme.spacing.tiny)
            .on_key_down(cx.listener(|this, event, _, cx| this.key_down(event, cx)))
            .children(rows)
            .children((!offers.is_empty()).then(|| wrap(&theme).children(offers)))
            .children(self.is_typed().then_some(add))
    }
}

impl DeclaredList {
    /// What the choice written as `value` is called.
    fn called(&self, value: &str, language: Language) -> SharedString {
        { self.choice(value) }
            .map_or_else(|| value.to_owned(), |choice| choice.label(language))
            .into()
    }

    /// A chip for each choice the list does not hold, which puts it there.
    fn offers(
        &mut self,
        theme: &Theme,
        language: Language,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let held = self.items(cx);
        let lacks = |value: &str| !held.iter().any(|(name, _)| name == value);
        let mut offers = Vec::new();
        for (index, choice) in self.decl.choices.clone().into_iter().enumerate() {
            let Some(value) = choice.value.as_str().filter(|value| lacks(value)) else {
                continue;
            };
            let value = value.to_owned();
            let chip = div()
                .id(("list-offer", index))
                .flex_none()
                .h(CHIP_HEIGHT)
                .px(chip_padding(theme))
                .flex()
                .items_center()
                .gap(theme.spacing.tiny)
                .rounded(theme.control_radius())
                .text_color(theme.colors.on_surface)
                .bg(theme.colors.surface_container_highest)
                .instant_states(
                    theme.colors.surface_container_highest,
                    theme.colors.on_surface,
                )
                .child(icon(theme, ICON_MORE).text_size(theme.typography.label_size))
                .child(choice.label(language))
                .keyboard_stop(&self.stops.of(("list-offer", index), cx), window, cx)
                .on_click(cx.listener(move |this, _, _, cx| this.choose(value.clone(), cx)));
            offers.push(chip.into_any_element());
        }
        offers
    }
}
