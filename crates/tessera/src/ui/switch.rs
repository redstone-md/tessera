// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! A switch, drawn as the family of controls of the theme has it.

use gpui::Div;
use gpui::{ElementId, Hsla, InteractiveElement, ParentElement, Stateful, Styled, div, px, white};

use super::state_layer_of;
use crate::motion::{InteractionState, mix};
use crate::theme::{Controls, Theme};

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
    let face = SwitchFace::of(theme);
    let shown = travel.clamp(0., 1.);
    // Off, the track has the color of the card it lies on, as in Material
    // 3; its outline shows where it is.
    let track = mix(face.ground, theme.colors.primary, shown);
    let stroke = mix(face.line, theme.colors.primary, shown);
    let dot = mix(face.dot_off, face.dot_on, shown);
    let place = Dot::at(travel, &face.size);
    div()
        .id(id)
        .flex_none()
        .relative()
        .w(px(face.size.width))
        .h(px(face.size.height))
        .rounded(theme.shape.full)
        .border(px(face.size.stroke))
        .border_color(state_layer_of(stroke, dot, state))
        .bg(state_layer_of(track, dot, state))
        .child(
            div()
                .absolute()
                .left(px(place.left))
                .top(px(place.top))
                .w(px(place.width))
                .h(px(place.height))
                .rounded(theme.shape.full)
                .bg(dot),
        )
}

/// The measures of a switch.
#[derive(Clone, Copy)]
struct SwitchSize {
    width: f32,
    height: f32,
    stroke: f32,
    /// How wide and high the dot is while it is off, and while it is on.
    off: (f32, f32),
    on: (f32, f32),
}

const MATERIAL_SWITCH: SwitchSize = SwitchSize {
    width: 44.,
    height: 24.,
    stroke: 2.,
    off: (12., 12.),
    on: (18., 18.),
};
const MACOS_SWITCH: SwitchSize = SwitchSize {
    width: 46.,
    height: 22.,
    stroke: 0.,
    off: (28., 18.),
    on: (28., 18.),
};
const FLUENT_SWITCH: SwitchSize = SwitchSize {
    width: 40.,
    height: 20.,
    stroke: 1.,
    off: (12., 12.),
    on: (14., 14.),
};

/// How the switch of a family of controls looks: its measures, and its
/// colors while it is off. On, its ground is the accent.
struct SwitchFace {
    size: SwitchSize,
    ground: Hsla,
    line: Hsla,
    dot_off: Hsla,
    dot_on: Hsla,
}

impl SwitchFace {
    fn of(theme: &Theme) -> Self {
        let colors = theme.colors;
        match theme.controls {
            // Off, the track has the color of the card it lies on, as in
            // Material 3; its outline shows where it is.
            Controls::Material => Self {
                size: MATERIAL_SWITCH,
                ground: colors.surface_container_highest,
                line: colors.outline,
                dot_off: colors.outline,
                dot_on: colors.on_primary,
            },
            Controls::MacOs => Self {
                size: MACOS_SWITCH,
                ground: theme.groove(),
                line: theme.groove(),
                dot_off: white(),
                dot_on: white(),
            },
            Controls::Fluent => Self {
                size: FLUENT_SWITCH,
                ground: colors.on_surface.opacity(0.04),
                line: colors.on_surface_variant,
                dot_off: colors.on_surface_variant,
                dot_on: colors.on_primary,
            },
        }
    }
}

/// Where the dot of a switch lies within the stroke of its track, and how
/// large it is.
#[derive(Debug, PartialEq)]
struct Dot {
    left: f32,
    top: f32,
    width: f32,
    height: f32,
}

impl Dot {
    /// The dot of a switch `travel` of its way on. It grows from its size
    /// off to its size on, and keeps as far from the end of the track it
    /// rests at as from the track's top and bottom. A spring that
    /// overshoots carries it no further than the ends of the track.
    fn at(travel: f32, size: &SwitchSize) -> Self {
        let shown = travel.clamp(0., 1.);
        let between = |off: f32, on: f32| off + (on - off) * shown;
        let width = between(size.off.0, size.on.0);
        let height = between(size.off.1, size.on.1);
        let inner = size.width - size.stroke * 2.;
        let top = (size.height - size.stroke * 2. - height) / 2.;
        let way = inner - width - top * 2.;
        let left = (top + way * travel).clamp(0., inner - width);
        Self {
            left,
            top,
            width,
            height,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dot_of_a_switch_grows_as_it_crosses_and_keeps_to_the_track() {
        for size in [MATERIAL_SWITCH, MACOS_SWITCH, FLUENT_SWITCH] {
            let inner = size.width - size.stroke * 2.;
            let off = Dot::at(0., &size);
            assert_eq!((off.width, off.height), size.off);
            assert_eq!(off.left, off.top);
            let on = Dot::at(1., &size);
            assert_eq!((on.width, on.height), size.on);
            assert_eq!(inner - on.left - on.width, on.top);
            // A spring far past either end leaves the dot against that end.
            assert_eq!(Dot::at(1.5, &size).left + on.width, inner);
            assert_eq!(Dot::at(-0.5, &size).left, 0.);
        }
    }
}
