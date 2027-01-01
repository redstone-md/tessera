// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The tiles of the quick settings: a button with an icon and a name over
//! a note, filled with the primary color while what it stands for is on,
//! and the narrow button beside one that unfolds what it has more to say.

use gpui::{
    Div, ElementId, Hsla, InteractiveElement, IntoElement, ParentElement, Pixels, SharedString,
    Stateful, Styled, div, px, white,
};

use super::{DISABLED_OPACITY, STRONG, icon, one_line, state_layer, state_layer_of};
use crate::motion::{InteractionState, mix};
use crate::theme::Theme;

/// How high a tile is.
pub const TILE_HEIGHT: Pixels = px(56.);

/// How wide the button beside a tile is that unfolds its details.
pub const TILE_MORE_WIDTH: Pixels = px(28.);

/// A chevron pointing down, and one pointing up.
const ICON_UNFOLD: &str = "\u{e70d}";
const ICON_FOLD: &str = "\u{e70e}";

/// What a tile says.
#[derive(Clone, Debug, PartialEq)]
pub struct TileFace {
    /// A character of the theme's icon font.
    pub glyph: SharedString,
    pub title: SharedString,
    /// What stands under the title: the state, or why it cannot be used.
    pub note: SharedString,
    /// Whether what the tile stands for is on.
    pub lit: bool,
    /// Whether a click on the tile does something.
    pub usable: bool,
}

/// A tile showing `face`, `lit` (0 to 1) of the way to the look of
/// something that is on, under a pointer in `state`. One that is not
/// usable is pale; whoever builds it gives it no click.
pub fn tile(
    theme: &Theme,
    id: impl Into<ElementId>,
    face: &TileFace,
    lit: f32,
    state: InteractionState,
) -> Stateful<Div> {
    let lit = lit.clamp(0., 1.);
    let colors = theme.colors;
    let ground = mix(colors.surface_container_highest, colors.primary, lit);
    let ink = mix(colors.on_surface, colors.on_primary, lit);
    let ground = match face.usable {
        true => state_layer_of(ground, ink, state),
        false => ground,
    };
    let note_ink = mix(colors.on_surface_variant, ink, lit);
    div()
        .id(id)
        .h(TILE_HEIGHT)
        .w_full()
        .min_w_0()
        .px(theme.spacing.small + theme.spacing.tiny)
        .flex()
        .items_center()
        .gap(theme.spacing.small)
        .rounded(theme.shape.medium)
        .bg(ground)
        .text_color(ink)
        .opacity(if face.usable { 1. } else { DISABLED_OPACITY })
        .child(icon(theme, face.glyph.clone()).flex_none())
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .min_w_0()
                        .font_weight(STRONG)
                        .child(one_line(face.title.clone())),
                )
                .child(
                    div()
                        .min_w_0()
                        .text_size(theme.typography.label_medium())
                        .text_color(note_ink)
                        .child(one_line(face.note.clone())),
                ),
        )
}

/// How a tile is built.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TileShape {
    /// The whole of it is filled, with the glyph beside the texts.
    #[default]
    Row,
    /// The glyph in a circle, which alone is filled, beside the texts.
    Pill,
    /// The glyph alone, in a circle as large as the tile.
    Round,
}

impl TileShape {
    /// The shape the option `look` names.
    pub fn named(name: Option<&str>) -> Self {
        match name {
            Some("pill") => Self::Pill,
            Some("round") => Self::Round,
            _ => Self::Row,
        }
    }
}

/// How large the circle of a tile of the shape [`TileShape::Pill`] is.
pub const PILL_CIRCLE: Pixels = px(36.);
/// How large the glyph in that circle is, and the one of a tile that is a
/// circle as a whole.
pub const PILL_GLYPH: Pixels = px(18.);
pub const ROUND_GLYPH: Pixels = px(26.);
/// How strong the ground of that circle is while the tile is off.
pub const PILL_REST: f32 = 0.08;
/// How far the circle stays from the edge of the tile.
const PILL_INSET: Pixels = px(14.);

/// The circle with the glyph of `face`, filled `lit` of the way: white
/// with the glyph in color on glass, as macOS has it. The glyph is `size`
/// high, and `rest` is how strong its ground is while it is off.
pub fn tile_circle(
    theme: &Theme,
    id: impl Into<ElementId>,
    face: &TileFace,
    size: Pixels,
    rest: f32,
    lit: f32,
    state: InteractionState,
) -> Stateful<Div> {
    let lit = lit.clamp(0., 1.);
    let colors = theme.colors;
    let (on, on_ink) = match theme.is_glass() {
        // The accent of a dark theme is too light to be read on white.
        true => (white(), {
            let accent = colors.primary;
            Hsla {
                l: accent.l.min(0.5),
                ..accent
            }
        }),
        false => (colors.primary, colors.on_primary),
    };
    let ground = mix(colors.on_surface.opacity(rest), on, lit);
    let ink = mix(colors.on_surface, on_ink, lit);
    let ground = match face.usable {
        true => state_layer_of(ground, ink, state),
        false => ground,
    };
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(theme.shape.full)
        .bg(ground)
        .text_color(ink)
        .opacity(if face.usable { 1. } else { DISABLED_OPACITY })
        .child(icon(theme, face.glyph.clone()).text_size(size))
}

/// The title and the note of `face` beside its circle.
pub fn tile_texts(theme: &Theme, face: &TileFace) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .child(
            div()
                .min_w_0()
                .font_weight(STRONG)
                .child(one_line(face.title.clone())),
        )
        .children((!face.note.is_empty()).then(|| {
            div()
                .min_w_0()
                .text_size(theme.typography.label_medium())
                .text_color(theme.colors.on_surface_variant)
                .child(one_line(face.note.clone()))
        }))
}

/// A tile of the shape [`TileShape::Pill`] out of its two parts.
pub fn tile_pill(theme: &Theme, circle: impl IntoElement, texts: impl IntoElement) -> Div {
    div()
        .size_full()
        .px(PILL_INSET)
        .flex()
        .items_center()
        .gap(theme.spacing.small)
        .child(circle)
        .child(texts)
}

/// The narrow button beside a tile that unfolds its details, or folds
/// them while they are `unfolded`.
pub fn tile_more(
    theme: &Theme,
    id: impl Into<ElementId>,
    unfolded: bool,
    state: InteractionState,
) -> Stateful<Div> {
    let colors = theme.colors;
    let ground = match unfolded {
        true => colors.secondary_container,
        false => colors.surface_container_highest,
    };
    let glyph = if unfolded { ICON_FOLD } else { ICON_UNFOLD };
    div()
        .id(id)
        .flex_none()
        .h(TILE_HEIGHT)
        .w(TILE_MORE_WIDTH)
        .flex()
        .items_center()
        .justify_center()
        .rounded(theme.shape.medium)
        .bg(state_layer(theme, ground, state))
        .text_color(colors.on_surface_variant)
        .child(icon(theme, glyph).text_size(theme.typography.label_small()))
}
