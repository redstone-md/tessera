// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What popups are made of: their title, rows, the titles over groups of
//! them, and a switch.

use std::sync::Arc;

use gpui::{
    Div, ElementId, FontWeight, InteractiveElement, IntoElement, ParentElement, Pixels,
    RenderImage, SharedString, Stateful, Styled, div, img, px,
};

use super::{icon, one_line, state_layer_of};
use crate::motion::{InteractionState, mix};
use crate::theme::Theme;

/// How high a row of a list is.
pub const ROW_HEIGHT: Pixels = px(56.);

/// The least height of a list of `rows` rows that takes the room the rest
/// of a popup leaves: all of a short one, and of a longer one its title
/// and two rows and a half, which shows there are more.
pub fn list_min_height(rows: usize) -> Pixels {
    const TITLE: Pixels = px(28.);
    const GAP: Pixels = px(8.);
    let least = (ROW_HEIGHT + GAP) * 2. + ROW_HEIGHT / 2.;
    // A list without rows says so in a line.
    TITLE + ((ROW_HEIGHT + GAP) * rows as f32).clamp(TITLE, least)
}

/// A switch, the stroke round its track, and the dot that crosses it,
/// smaller while the switch is off, as in the Material 3 switch.
const SWITCH_WIDTH: f32 = 44.;
const SWITCH_HEIGHT: f32 = 24.;
const SWITCH_STROKE: f32 = 2.;
const SWITCH_DOT_OFF: f32 = 12.;
const SWITCH_DOT_ON: f32 = 18.;

/// The side of the picture a row of a list begins with.
const ROW_IMAGE: Pixels = px(24.);

/// What a row of a list begins with: a glyph of the icon font, or the
/// picture of an application.
pub enum RowMark {
    Glyph(&'static str),
    Image(Arc<RenderImage>),
}

impl From<&'static str> for RowMark {
    fn from(glyph: &'static str) -> Self {
        Self::Glyph(glyph)
    }
}

/// A row of a list: an icon, then a title over a note, or the title alone
/// where the note is empty. `lit` marks the row of what is in use. What is
/// added to it comes after the text. It lies on a floating panel, as a
/// card does, and is rounded as one.
pub fn list_row(
    theme: &Theme,
    mark: impl Into<RowMark>,
    lit: bool,
    title: impl Into<SharedString>,
    note: impl Into<SharedString>,
) -> Div {
    let (ground, tint) = if lit {
        (theme.colors.secondary_container, theme.colors.primary)
    } else {
        (
            theme.colors.surface_container_high,
            theme.colors.on_surface_variant,
        )
    };
    let mark = match mark.into() {
        RowMark::Glyph(glyph) => icon(theme, glyph).text_color(tint).into_any_element(),
        RowMark::Image(image) => img(image).size(ROW_IMAGE).into_any_element(),
    };
    let note: SharedString = note.into();
    div()
        .h(ROW_HEIGHT)
        .flex_none()
        .px(theme.spacing.medium)
        .flex()
        .items_center()
        .gap(theme.spacing.medium)
        .rounded(theme.card_radius())
        .bg(ground)
        .child(div().flex_none().child(mark))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(div().min_w_0().font_weight(STRONG).child(one_line(title)))
                .children((!note.is_empty()).then(|| {
                    div()
                        .min_w_0()
                        .text_size(theme.typography.label_medium())
                        .text_color(theme.colors.on_surface_variant)
                        .child(one_line(note))
                })),
        )
}

/// The weight of what heads other text. The fonts of Windows have no cut
/// between regular and semibold, so a medium one may show as regular.
pub const STRONG: FontWeight = FontWeight::SEMIBOLD;

/// What a popup or a dialog is called, at its top.
pub fn panel_title(theme: &Theme, text: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .min_w_0()
        .px(theme.spacing.small)
        .text_size(theme.typography.title_medium())
        .font_weight(STRONG)
        .text_color(theme.colors.on_surface)
        .child(one_line(text))
}

/// The title over a group of rows.
pub fn list_title(theme: &Theme, text: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .px(theme.spacing.small)
        .pt(theme.spacing.tiny)
        .text_size(theme.typography.label_medium())
        .font_weight(STRONG)
        .text_color(theme.colors.on_surface_variant)
        .child(one_line(text))
}

/// A switch whose dot is `travel` of its way to the side that means on,
/// under a pointer in `state`. Off, its track is outlined on the surface
/// it lies on and its dot is small; on, the track is filled and the dot
/// grows. The switch keeps its size either way.
pub fn switch(
    theme: &Theme,
    id: impl Into<ElementId>,
    travel: f32,
    state: InteractionState,
) -> Stateful<Div> {
    let shown = travel.clamp(0., 1.);
    // Off, the track has the color of the card it lies on, as in Material
    // 3; its outline shows where it is.
    let off = theme.colors.surface_container_highest;
    let track = mix(off, theme.colors.primary, shown);
    let stroke = mix(theme.colors.outline, theme.colors.primary, shown);
    let dot = mix(theme.colors.outline, theme.colors.on_primary, shown);
    let place = Dot::at(travel);
    div()
        .id(id)
        .flex_none()
        .relative()
        .w(px(SWITCH_WIDTH))
        .h(px(SWITCH_HEIGHT))
        .rounded(theme.shape.full)
        .border(px(SWITCH_STROKE))
        .border_color(state_layer_of(stroke, dot, state))
        .bg(state_layer_of(track, dot, state))
        .child(
            div()
                .absolute()
                .left(px(place.left))
                .top(px(place.top))
                .size(px(place.size))
                .rounded(theme.shape.full)
                .bg(dot),
        )
}

/// Where the dot of a switch lies within the stroke of its track, and how
/// large it is.
#[derive(Debug, PartialEq)]
struct Dot {
    left: f32,
    top: f32,
    size: f32,
}

impl Dot {
    /// The dot of a switch `travel` of its way on. It grows from its size
    /// off to its size on, and keeps as far from the end of the track it
    /// rests at as from the track's top and bottom. A spring that
    /// overshoots carries it no further than the ends of the track.
    fn at(travel: f32) -> Self {
        let shown = travel.clamp(0., 1.);
        let size = SWITCH_DOT_OFF + (SWITCH_DOT_ON - SWITCH_DOT_OFF) * shown;
        let inner = SWITCH_WIDTH - SWITCH_STROKE * 2.;
        let top = (SWITCH_HEIGHT - SWITCH_STROKE * 2. - size) / 2.;
        let way = inner - size - top * 2.;
        let left = (top + way * travel).clamp(0., inner - size);
        Self { left, top, size }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dot_of_a_switch_grows_as_it_crosses_and_keeps_to_the_track() {
        let inner = SWITCH_WIDTH - SWITCH_STROKE * 2.;
        let off = Dot::at(0.);
        assert_eq!(off.size, SWITCH_DOT_OFF);
        assert_eq!(off.left, off.top);
        let on = Dot::at(1.);
        assert_eq!(on.size, SWITCH_DOT_ON);
        assert_eq!(inner - on.left - on.size, on.top);
        // A spring far past either end leaves the dot against that end.
        assert_eq!(Dot::at(1.5).left + SWITCH_DOT_ON, inner);
        assert_eq!(Dot::at(-0.5).left, 0.);
    }

    #[test]
    fn a_list_keeps_room_for_its_rows_up_to_two_and_a_half() {
        let row = ROW_HEIGHT + px(8.);
        // The title and the line that says there is nothing.
        assert_eq!(list_min_height(0), px(56.));
        assert_eq!(list_min_height(2) - list_min_height(1), row);
        assert_eq!(list_min_height(3), list_min_height(30));
        assert!(list_min_height(3) < list_min_height(2) + row);
    }
}
