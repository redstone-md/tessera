// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Building blocks shared by shell surfaces.

mod arc;
mod arriving;
mod button;
mod chip;
mod choice;
mod dots;
pub mod focus;
mod level;
mod list;
pub mod qr;
mod segment;
mod slider;
pub mod spread;
mod switch;
mod tile;
mod tooltip;
mod transport;

use std::f32::consts::TAU;

use std::panic::Location;

use gpui::{
    App, AvailableSpace, Bounds, Canvas, Div, Element, ElementId, Font, FontWeight,
    GlobalElementId, Hsla, InspectorElementId, IntoElement, LayoutId, ParentElement, PathBuilder,
    Pixels, ShapedLine, SharedString, Size, StatefulInteractiveElement, Style, Styled, TextRun,
    Window, canvas, div, fill, font, point, px, size,
};

use crate::motion::{InteractionState, mix};
use crate::platform::{NativeSurface, Place};
use crate::theme::Theme;

pub use arc::paint_arc;
pub use arriving::{Arriving, arriving};
pub use button::round_button;
pub use chip::chip;
pub use choice::moved;
pub use choice::{Chooser, Pick, choice_button, choice_colors, choice_row, choice_row_of};
pub use dots::dot_text;
pub use focus::KeyboardStop;
pub use level::{level_row, level_sign};
pub use list::{ROW_HEIGHT, RowMark, STRONG, list_min_height, list_row, list_title, panel_title};
pub use segment::{segment, segmented_width};
pub use slider::Slider;
pub use switch::switch;
pub use tile::{
    PILL_CIRCLE, PILL_GLYPH, PILL_REST, ROUND_GLYPH, TileFace, TileShape, tile, tile_circle,
    tile_more, tile_pill, tile_texts,
};
pub use tooltip::{tooltip, tooltip_under};
pub use transport::{Transport, transport};

/// Ends the hover of what the pointer was on when it left `window`. GPUI
/// learns that the pointer left but goes on taking it to be where it was
/// last seen, so the root view of every window calls this as it renders,
/// which it does when the pointer leaves.
pub fn release_hover(window: &Window) {
    let position = window.mouse_position();
    let inside = position.x >= px(0.) && position.y >= px(0.);
    if !window.is_window_hovered()
        && inside
        && let Ok(native) = NativeSurface::of(window)
    {
        native.forget_pointer();
    }
}

/// How strong the line round what floats over the desktop is.
const OUTLINE_STRENGTH: f32 = 0.7;

/// What a widget of a popup is while it has nothing to show: it takes no
/// room and, being out of the flow, no gap between its neighbors either.
pub fn absent() -> Div {
    div().absolute()
}

/// A thin line round a floating surface with corners of `radius`, to be its
/// last child: it keeps the surface apart from a dark window under it.
pub fn outline_ring(theme: &Theme, radius: Pixels) -> Div {
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .rounded(radius)
        .border_1()
        .border_color(match theme.is_glass() {
            true => crate::glass::rim(),
            false => theme.colors.outline_variant.opacity(OUTLINE_STRENGTH),
        })
}

/// A floating, fully rounded container that holds a group of bar content.
pub fn pill(theme: &Theme) -> Div {
    div()
        .h(theme.bar.pill_height)
        .px(theme.spacing.medium)
        .flex()
        .items_center()
        .gap(theme.spacing.small)
        .rounded(theme.bar.radius)
        .bg(theme.on_bar(theme.colors.surface_container))
        .text_size(theme.typography.label_size)
        .text_color(theme.colors.on_surface)
}

/// How far below the middle of its line an icon is drawn, in parts of its
/// size: the icon font draws its characters that much above it, which
/// shows beside a text.
const ICON_DROP: f32 = 0.08;

/// An icon: `glyph` is a character of the theme's icon font.
pub fn icon(theme: &Theme, glyph: impl Into<SharedString>) -> Div {
    div()
        .relative()
        .top(theme.typography.icon_size * ICON_DROP)
        .font_family(theme.typography.icon_family)
        .text_size(theme.typography.icon_size)
        .child(glyph.into())
}

/// How much of the mark of Tessera lies between two of its tiles, and how
/// round the corners of a tile are, in parts of its side.
const LOGO_GAP: f32 = 0.1;
const LOGO_CORNER: f32 = 0.3;

/// The mark of Tessera, `size` wide and high, in `color`: three tiles in
/// a row and a longer one under the middle of them, set like the stones
/// of a mosaic, which together stand as a T. `assets/logo.svg` is the
/// same drawing.
pub fn logo(size: Pixels, color: Hsla) -> Div {
    let gap = size * LOGO_GAP;
    let tile = (size - gap * 2.) / 3.;
    let step = tile + gap;
    let piece = |left: Pixels, top: Pixels, height: Pixels, corner: Pixels| {
        div()
            .absolute()
            .left(left)
            .top(top)
            .w(tile)
            .h(height)
            .rounded(corner)
            .bg(color)
    };
    let stem = piece(step, step, size - step, tile / 2.);
    div()
        .relative()
        .size(size)
        .flex_none()
        .children((0..3).map(|at| piece(step * at as f32, px(0.), tile, tile * LOGO_CORNER)))
        .child(stem)
}

/// A line that is wavy up to `level`, from 0 to 1, and straight after it.
/// The wave travels as the level changes. In a theme without a wave it is
/// a straight bar.
pub fn wave_meter(theme: &Theme, level: f32) -> impl IntoElement + use<> {
    wave_line(theme, level).w(theme.meter.width).flex_none()
}

/// The line of [`wave_meter`], as wide as the place it is put in.
pub fn wave_bar(theme: &Theme, level: f32) -> impl IntoElement + use<> {
    wave_line(theme, level).w_full()
}

fn wave_line(theme: &Theme, level: f32) -> Canvas<()> {
    let theme = *theme;
    let metrics = theme.meter;
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| paint_wave(bounds, level.clamp(0., 1.), &theme, window),
    )
    .h(metrics.amplitude * 2. + metrics.stroke)
}

/// A level as a straight bar on its groove.
fn paint_level(bounds: Bounds<Pixels>, level: f32, theme: &Theme, window: &mut Window) {
    let radius = bounds.size.height / 2.;
    window.paint_quad(fill(bounds, theme.groove()).corner_radii(radius));
    // A bar shorter than it is thick would lose its round ends.
    let width = (bounds.size.width * level).max(bounds.size.height);
    if level > 0. {
        let reached = Bounds::new(bounds.origin, size(width, bounds.size.height));
        window.paint_quad(fill(reached, theme.colors.primary).corner_radii(radius));
    }
}

fn paint_wave(bounds: Bounds<Pixels>, level: f32, theme: &Theme, window: &mut Window) {
    /// The distance between the points the wave is drawn through.
    const STEP: Pixels = px(1.);

    let metrics = theme.meter;
    if metrics.amplitude <= px(0.) {
        return paint_level(bounds, level, theme, window);
    }
    let middle = bounds.origin.y + bounds.size.height / 2.;
    let left = bounds.origin.x + metrics.stroke / 2.;
    let right = bounds.origin.x + bounds.size.width - metrics.stroke / 2.;
    let split = left + (right - left) * level;

    if split - left >= STEP {
        // The phase follows the level, so a changing level moves the wave.
        let phase = level * TAU * 3.;
        let mut wave = PathBuilder::stroke(metrics.stroke);
        let mut x = left;
        let mut started = false;
        while x <= split {
            let turn = (x - left) / metrics.wavelength;
            let y = middle + metrics.amplitude * (turn * TAU - phase).sin();
            if started {
                wave.line_to(point(x, y));
            } else {
                wave.move_to(point(x, y));
                started = true;
            }
            x += STEP;
        }
        if let Ok(path) = wave.build() {
            window.paint_path(path, theme.colors.primary);
        }
    }
    let rest = if split - left >= STEP {
        split + metrics.gap
    } else {
        left
    };
    if right - rest >= STEP {
        let mut line = PathBuilder::stroke(metrics.stroke);
        line.move_to(point(rest, middle));
        line.line_to(point(right, middle));
        if let Ok(path) = line.build() {
            window.paint_path(path, theme.groove());
        }
    }
}

/// How much of itself a control shows while it cannot be used.
pub const DISABLED_OPACITY: f32 = 0.38;

/// How much of the content color covers a hovered control.
const HOVER_LAYER: f32 = 0.08;

/// How much of it covers a pressed one, in place of the hover layer.
const PRESS_LAYER: f32 = 0.10;

/// How much of the content color covers a control in `state`: the hover
/// layer, or the press layer while that is stronger.
pub fn layer_share(state: InteractionState) -> f32 {
    (HOVER_LAYER * state.hover).max(PRESS_LAYER * state.press)
}

/// `base` as it looks under the pointer, for a control on a surface whose
/// content is `on_surface`.
pub fn state_layer(theme: &Theme, base: Hsla, state: InteractionState) -> Hsla {
    state_layer_of(base, theme.colors.on_surface, state)
}

/// `base` as it looks under the pointer: tinted toward `content`, the
/// color of what is drawn on it, such as `on_primary` on a `primary` fill.
pub fn state_layer_of(base: Hsla, content: Hsla, state: InteractionState) -> Hsla {
    mix(base, content, layer_share(state))
}

/// The hover and press layers of a control as styles that change at once,
/// for controls too many to animate one by one, such as the rows of a
/// folder.
pub trait InstantStates: StatefulInteractiveElement {
    /// The layers of `content` over `base`. A transparent `base`, a
    /// control without a fill of its own, takes the layer alone over what
    /// it lies on.
    fn instant_states(self, base: Hsla, content: Hsla) -> Self {
        let layer = move |share: f32| {
            if base.a > 0. {
                mix(base, content, share)
            } else {
                content.opacity(share)
            }
        };
        let (hovered, pressed) = (layer(HOVER_LAYER), layer(PRESS_LAYER));
        self.hover(move |style| style.bg(hovered))
            .active(move |style| style.bg(pressed))
    }
}

impl<E: StatefulInteractiveElement> InstantStates for E {}

/// A row that keeps `center` in the middle regardless of the side widths.
/// Where the sides have no room for that, `lead` is the width `start` is
/// given instead: `center` stands right after it, and what still does not
/// fit is cut off at the far end of `start` and at the near end of `end`.
pub fn centered_row(theme: &Theme, start: Div, center: Div, end: Div, lead: Option<Pixels>) -> Div {
    let row = div()
        .size_full()
        .flex()
        .items_center()
        .px(theme.spacing.small);
    let side = || div().flex().min_w_0().overflow_hidden();
    if let Some(lead) = lead {
        return row
            .gap(theme.spacing.small)
            .child(side().flex_none().w(lead).justify_start().child(start))
            .child(center.flex_none())
            .child(side().flex_1().justify_end().child(end));
    }
    row.child(side().flex_1().justify_start().child(start))
        .child(center.flex_none())
        .child(side().flex_1().justify_end().child(end))
}

/// What stands for the part of a text that was cut off.
const CUT: &str = "\u{2026}";

/// The `beginning` of a text with the mark that the rest was cut off, which
/// stands right after the last thing that is not a space.
fn cut_after(beginning: &str) -> String {
    format!("{}{CUT}", beginning.trim_end())
}

/// How far over its room a text may be before it is cut; shaping a text
/// twice does not give the same width to the last fraction.
const CUT_SLACK: f32 = 0.5;

/// How wide `text` is in the font `family` of `weight` at `size`, by the
/// advances of its characters: for what is measured before any window can
/// shape it, as a menu is before it opens. Shaping, as [`text_width`]
/// does, also counts kerning and ligatures.
pub fn advance_width(
    text: &str,
    family: &'static str,
    weight: FontWeight,
    size: Pixels,
    cx: &App,
) -> Pixels {
    let system = cx.text_system();
    let id = system.resolve_font(&Font {
        weight,
        ..font(family)
    });
    { text.chars() }
        .filter_map(|letter| system.advance(id, size, letter).ok())
        .fold(px(0.), |width, advance| width + advance.width)
}

/// How wide `text` is on one line in the font `family` at `size`.
pub fn text_width(
    text: &SharedString,
    family: &'static str,
    size: Pixels,
    window: &Window,
) -> Pixels {
    let run = TextRun {
        len: text.len(),
        font: font(family),
        color: Hsla::default(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line = window
        .text_system()
        .shape_line(text.clone(), size, &[run], None);
    line.width
}

/// `text` on one line in the text style around it, as wide as the text
/// and no wider than the room it gets, its end cut off and marked where
/// it does not fit. A line break in it counts as a space.
///
/// GPUI can cut a text too, but measures a text that may not wrap only
/// once, without a limit, and so never cuts it, and loses count of the
/// bytes of a text that may wrap when it cuts it a second time. The
/// cut is found here by shaping the text with its mark, the way it is
/// drawn, instead of adding up the widths of single characters.
pub fn one_line(text: impl Into<SharedString>) -> OneLine {
    let text = text.into();
    let text = if text.contains(['\n', '\r']) {
        text.replace(['\n', '\r'], " ").into()
    } else {
        text
    };
    OneLine { text }
}

/// The element [`one_line`] makes.
pub struct OneLine {
    text: SharedString,
}

impl OneLine {
    /// The text shaped in the text style around it, cut to `room` if one
    /// is given and the text is `whole` wide and does not fit.
    fn shaped(&self, room: Option<(Pixels, Pixels)>, window: &Window) -> ShapedLine {
        let style = window.text_style();
        let size = style.font_size.to_pixels(window.rem_size());
        let shape = |text: SharedString| {
            let run = style.to_run(text.len());
            window.text_system().shape_line(text, size, &[run], None)
        };
        let room = match room {
            Some((room, whole)) if whole > room + px(CUT_SLACK) => room,
            _ => return shape(self.text.clone()),
        };
        // The longest beginning that fits with the mark after it, found by
        // shaping, which is what tells how wide a text is drawn.
        let ends: Vec<usize> = self.text.char_indices().map(|(end, _)| end).collect();
        let cut = |kept: usize| shape(cut_after(&self.text[..ends[kept]]).into());
        let (mut fits, mut over) = (0, ends.len());
        while over - fits > 1 {
            let kept = fits + (over - fits) / 2;
            if cut(kept).width <= room + px(CUT_SLACK) {
                fits = kept;
            } else {
                over = kept;
            }
        }
        cut(fits)
    }
}

impl IntoElement for OneLine {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for OneLine {
    /// How wide the whole text is.
    type RequestLayoutState = Pixels;
    type PrepaintState = ShapedLine;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        _: &mut App,
    ) -> (LayoutId, Pixels) {
        let whole = self.shaped(None, window).width.ceil();
        let height = window.line_height();
        let layout = window.request_measured_layout(Style::default(), move |known, room, _, _| {
            let room = known.width.or(match room.width {
                AvailableSpace::Definite(room) => Some(room),
                _ => None,
            });
            Size {
                width: room.map_or(whole, |room| room.min(whole)),
                height,
            }
        });
        (layout, whole)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        whole: &mut Pixels,
        window: &mut Window,
        _: &mut App,
    ) -> ShapedLine {
        self.shaped(Some((bounds.size.width, *whole)), window)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Pixels,
        line: &mut ShapedLine,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Err(error) = line.paint(bounds.origin, window.line_height(), window, cx) {
            report!("a line of text was not drawn: {error:#}");
        }
    }
}

/// What a folder is called and drawn with.
pub fn place_look(place: Place) -> (&'static str, &'static str) {
    match place {
        Place::Home => ("Home", "\u{e80f}"),
        Place::Desktop => ("Desktop", "\u{e7f4}"),
        Place::Documents => ("Documents", "\u{e8a5}"),
        Place::Downloads => ("Downloads", "\u{e896}"),
        Place::Pictures => ("Pictures", "\u{e8b9}"),
        Place::Music => ("Music", "\u{ec4f}"),
        Place::Videos => ("Videos", "\u{e714}"),
    }
}
