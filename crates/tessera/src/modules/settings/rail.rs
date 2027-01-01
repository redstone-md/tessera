// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The rail of the settings: the search, the parts with a mark that
//! glides to the one shown, and what ends or restarts Tessera.

use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use super::map::{Route, Section};
use super::page::title;
use super::{Control, ICON_QUIT, ICON_RESTART, RAIL_GAP, RAIL_ITEM, RAIL_WIDTH, Settings};
use crate::i18n::Language;
use crate::motion::{Interaction, mix};
use crate::theme::Theme;
use crate::ui::focus::KeyboardStop;
use crate::ui::{icon, layer_share};

/// How far the text of a line moves aside as the pointer comes on it.
const NUDGE: f32 = 2.;

impl Settings {
    /// The rail: the title, the search, the parts with a mark behind the
    /// one shown, and at the bottom what ends or restarts Tessera.
    pub(super) fn rail(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        // What is found belongs to no part.
        let marked = f32::from(u8::from(self.query.is_none()));
        if self.marked.target() != marked {
            self.marked.animate_to(marked);
        }
        let (mark, marked) = (self.mark.value(window), self.marked.value(window));
        let mut parts = Vec::new();
        for section in Section::ALL {
            let part = section.part();
            // The color of a line follows the mark as it passes.
            let near = 1. - (mark - section.place() as f32).abs();
            let lit = near.clamp(0., 1.) * marked;
            let control = Control::Open(Route::of(section));
            parts.push(self.rail_item(control, part.glyph, part.title, lit, window, cx));
        }
        let restart = (Control::Restart, ICON_RESTART, "Restart Tessera");
        let quit = (Control::Quit, ICON_QUIT, "Quit Tessera");
        let ends = [restart, quit]
            .map(|(control, glyph, text)| self.rail_item(control, glyph, text, 0., window, cx));
        let mark = div()
            .absolute()
            .left(px(0.))
            .right(px(0.))
            .top((RAIL_ITEM + RAIL_GAP) * mark)
            .h(RAIL_ITEM)
            .rounded(theme.shape.full)
            .bg(theme.colors.secondary_container)
            .opacity(marked.clamp(0., 1.));
        let column = || div().flex().flex_col().gap(RAIL_GAP);
        div()
            .flex_none()
            .w(RAIL_WIDTH)
            .flex()
            .flex_col()
            .gap(theme.spacing.medium)
            .child(title(language.say("Settings")).px(theme.spacing.small))
            .child(div().flex_none().flex().child(self.search.clone()))
            .child(column().relative().child(mark).children(parts))
            .child(div().flex_1())
            .child(column().children(ends))
            .into_any_element()
    }

    /// A line of the rail: an icon and a text, `lit` as far as it is the
    /// part shown.
    fn rail_item(
        &mut self,
        control: Control,
        glyph: &'static str,
        text: &'static str,
        lit: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let state = { self.interactions.entry(control.clone()) }
            .or_insert_with(|| Interaction::new(&theme.motion))
            .state(window);
        let color = mix(theme.colors.on_surface_variant, theme.colors.primary, lit);
        let layer = layer_share(state);
        let action = control.clone();
        let item = div()
            .id(SharedString::from(format!("rail {control:?}")))
            .relative()
            .h(RAIL_ITEM)
            .px(theme.spacing.medium)
            .flex()
            .items_center()
            .gap(theme.spacing.small + theme.spacing.tiny)
            .rounded(theme.shape.full)
            // The mark behind the part shown is seen through it.
            .bg(theme.colors.on_surface.opacity(layer.clamp(0., 1.)))
            .text_color(color)
            .child(icon(&theme, glyph))
            .child(
                div()
                    .relative()
                    .left(px(NUDGE * state.hover))
                    .child(Language::of(cx).say(text)),
            )
            .keyboard_stop(&self.stops.of(control.clone(), cx), window, cx)
            .on_click(cx.listener(move |this, _, _, cx| this.act(&action, cx)));
        Interaction::track(item, cx, move |this: &mut Self| {
            this.interactions.get_mut(&control)
        })
        .into_any_element()
    }
}
