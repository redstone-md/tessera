// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The rail of the settings: the search, the parts with a mark that
//! glides to the one shown, and what ends or restarts Tessera.

use gpui::{
    AnyElement, Context, Div, InteractiveElement, IntoElement, ParentElement, Pixels, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px, rgb, white,
};

use super::map::{Route, Section};
use super::page::title;
use super::{Control, ICON_QUIT, ICON_RESTART, RAIL_GAP, RAIL_ITEM, RAIL_WIDTH, Settings};
use crate::i18n::Language;
use crate::motion::{Interaction, mix};
use crate::popup::Popups;
use crate::theme::{Controls, Theme};
use crate::ui::focus::KeyboardStop;
use crate::ui::{icon, layer_share};

/// The tiles behind the icons of the parts, in the order of the rail, as
/// the settings of macOS color theirs.
const TINTS: [u32; 9] = [
    0x1f_84f0, 0x6c_5ce7, GREY, 0xe8_4a8a, 0xf2_7d16, 0x17_a2b8, 0x2f_a8f5, 0x9b_4de0, GREY,
];
const GREY: u32 = 0x8e_8e93;

/// The side of such a tile.
const TILE: Pixels = px(22.);

/// The button that closes the window, and the two beside it that do
/// nothing for a window of this kind.
const CLOSE_DOT: u32 = 0xff_5f57;
const WINDOW_DOT: Pixels = px(12.);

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
            let tint = TINTS[section.place() % TINTS.len()];
            parts.push(self.rail_item(control, (part.glyph, tint), part.title, lit, window, cx));
        }
        let restart = (Control::Restart, ICON_RESTART, "Restart Tessera");
        let quit = (Control::Quit, ICON_QUIT, "Quit Tessera");
        let ends = [restart, quit].map(|(control, glyph, text)| {
            self.rail_item(control, (glyph, GREY), text, 0., window, cx)
        });
        let mark = div()
            .absolute()
            .left(px(0.))
            .right(px(0.))
            .top((RAIL_ITEM + RAIL_GAP) * mark)
            .h(RAIL_ITEM)
            .rounded(line_radius(&theme))
            .bg(theme.chosen().0)
            .opacity(marked.clamp(0., 1.))
            .children((theme.controls == Controls::Fluent).then(|| {
                // The short bar at the start of the line that is shown.
                div()
                    .absolute()
                    .left_0()
                    .top(RAIL_ITEM * 0.28)
                    .h(RAIL_ITEM * 0.44)
                    .w(px(3.))
                    .rounded(theme.shape.full)
                    .bg(theme.colors.primary)
            }));
        let head = match theme.controls {
            Controls::MacOs => window_buttons(&theme).into_any_element(),
            _ => title(language.say("Settings"))
                .px(theme.spacing.small)
                .into_any_element(),
        };
        let column = || div().flex().flex_col().gap(RAIL_GAP);
        div()
            .flex_none()
            .w(RAIL_WIDTH)
            .flex()
            .flex_col()
            .gap(theme.spacing.medium)
            .child(head)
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
        (glyph, tint): (&'static str, u32),
        text: &'static str,
        lit: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let state = { self.interactions.entry(control.clone()) }
            .or_insert_with(|| Interaction::new(&theme.motion))
            .state(window);
        let rest = match theme.controls {
            Controls::Material => theme.colors.on_surface_variant,
            _ => theme.colors.on_surface,
        };
        let color = mix(rest, theme.chosen().1, lit);
        let picture = match theme.controls {
            Controls::MacOs => icon_tile(&theme, glyph, tint),
            _ => icon(&theme, glyph),
        };
        let layer = layer_share(state);
        let action = control.clone();
        let item = div()
            .id(SharedString::from(format!("rail {control:?}")))
            .relative()
            .h(RAIL_ITEM)
            .px(match theme.controls {
                Controls::MacOs => theme.spacing.small,
                _ => theme.spacing.medium,
            })
            .flex()
            .items_center()
            .gap(theme.spacing.small + theme.spacing.tiny)
            .rounded(line_radius(&theme))
            // The mark behind the part shown is seen through it.
            .bg(theme.colors.on_surface.opacity(layer.clamp(0., 1.)))
            .text_color(color)
            .child(picture)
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

/// The corners of a line of the rail.
fn line_radius(theme: &Theme) -> Pixels {
    match theme.controls {
        Controls::MacOs => px(9.),
        _ => theme.control_radius(),
    }
}

/// `glyph` in white on a small tile of `tint`.
fn icon_tile(theme: &Theme, glyph: &'static str, tint: u32) -> Div {
    div()
        .flex_none()
        .size(TILE)
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .bg(rgb(tint))
        .text_color(white())
        .child(icon(theme, glyph).text_size(px(13.)))
}

/// The three buttons at the corner of a window of macOS.
fn window_buttons(theme: &Theme) -> Div {
    let dot = |color| {
        let dot = div().flex_none().size(WINDOW_DOT).rounded(theme.shape.full);
        dot.bg(color)
    };
    let idle = theme.groove();
    let close = dot(rgb(CLOSE_DOT).into())
        .id("close-settings")
        .cursor_pointer()
        .hover(|dot| dot.opacity(0.75))
        .on_click(|_, _, cx| Popups::close(cx));
    div()
        .flex_none()
        .h(px(20.))
        .px(theme.spacing.small)
        .flex()
        .items_center()
        .gap(px(8.))
        .child(close)
        .child(dot(idle))
        .child(dot(idle))
}
