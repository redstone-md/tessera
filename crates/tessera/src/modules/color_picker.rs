// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The action `pick-color`: a glass follows the pointer and shows what is
//! under it in large dots; a click copies the color in the middle as
//! `#rrggbb`. The colors are those the displays showed as it was asked for.

mod config;
mod picture;

use std::sync::Arc;

use gpui::{
    AnyElement, App, AsyncApp, BoxShadow, ClipboardItem, Context, CursorStyle, FocusHandle,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent,
    ParentElement, Pixels, Point, Render, StatefulInteractiveElement, Styled, Window, WindowHandle,
    black, canvas, div, fill, point, px, rgb, size,
};

use crate::actions::{Action, Actions};
use crate::banners::{Banners, Notice};
use crate::i18n::Language;
use crate::module::{Module, WidgetRegistry};
use crate::notch::{News, Notch};
use crate::platform::{Display, pointer_at};
use crate::popup::retire_floating;
use crate::shell::Shell;
use crate::theme::Theme;
use crate::ui::{STRONG, release_hover};
use crate::veil::open_veil;
pub use config::PickerConfig;
use picture::Picture;

pub const ICON_PICKER: &str = "\u{ef3c}";

/// How many pixels the glass shows on a side, and how far from the pointer
/// it stands.
const ACROSS: i32 = 11;
const AWAY: f32 = 22.;
/// What is left around the dots, so that none is over the round corners.
const RIM: f32 = 8.;
/// The room of the color under the glass.
const FOOT: f32 = 34.;
/// A window that is nothing but transparent lets the pointer through.
const HARDLY: f32 = 0.005;

pub struct ColorPickerModule;

impl Module for ColorPickerModule {
    fn name(&self) -> &'static str {
        "color-picker"
    }

    fn register(&self, _: &mut WidgetRegistry) -> anyhow::Result<()> {
        Ok(())
    }

    fn actions(&self, actions: &mut Actions) -> anyhow::Result<()> {
        actions.register("pick-color", Action::new(|_, cx| pick(cx)))
    }
}

#[derive(Default)]
struct Picking(Vec<WindowHandle<PickView>>);

impl gpui::Global for Picking {}

impl Picking {
    fn close(cx: &mut App) {
        for veil in std::mem::take(&mut cx.default_global::<Self>().0) {
            veil.update(cx, |_, window, cx| retire_floating(window, cx))
                .ok();
        }
    }
}

/// Covers every display to have a color picked; asked again meanwhile, it
/// leaves it.
fn pick(cx: &mut App) {
    if !cx.default_global::<Picking>().0.is_empty() {
        return Picking::close(cx);
    }
    let displays = Display::all();
    let pictures = cx.background_executor().spawn(async move {
        { displays.into_iter() }
            .map(|display| (display, Picture::of(&display)))
            .collect::<Vec<_>>()
    });
    cx.spawn(async move |cx: &mut AsyncApp| {
        let pictures = pictures.await;
        cx.update(|cx| {
            let under = pointer_at().and_then(Display::at);
            for (display, picture) in pictures {
                let keyboard = under.is_none_or(|under| under.key == display.key);
                let opened = picture.and_then(|picture| {
                    open_veil(display, keyboard, cx, move |cx| {
                        PickView::new(display, picture, cx)
                    })
                });
                match opened {
                    Ok(veil) => cx.default_global::<Picking>().0.push(veil),
                    Err(error) => report!("no color is picked on a display: {error:#}"),
                }
            }
        })
        .ok();
    })
    .detach();
}

/// Copies `color` and tells of it.
fn copy(color: u32, cx: &mut App) {
    let written = Shell::config(cx).picker.format.write(color);
    cx.write_to_clipboard(ClipboardItem::new_string(written.clone()));
    let language = Language::of(cx);
    let news = News::Words {
        glyph: ICON_PICKER,
        text: written.clone().into(),
    };
    if !Notch::announce(&news, cx) {
        let notice = Notice {
            app: language.say("Color picker").to_owned(),
            title: written,
            body: language.say("Copied").to_owned(),
            glyph: Some(ICON_PICKER),
            ..Notice::default()
        };
        Banners::post(notice, cx);
    }
}

struct PickView {
    config: PickerConfig,
    display: Display,
    picture: Arc<Picture>,
    /// Where the pointer is, while it is on this display.
    pointer: Option<Point<Pixels>>,
    focus: FocusHandle,
    focused: bool,
}

impl PickView {
    fn new(display: Display, picture: Picture, cx: &mut Context<Self>) -> Self {
        Self {
            config: Shell::config(cx).picker.clone(),
            display,
            picture: Arc::new(picture),
            pointer: None,
            focus: cx.focus_handle(),
            focused: false,
        }
    }

    /// The pixel of the picture under `position`.
    fn pixel(&self, position: Point<Pixels>) -> (i32, i32) {
        let scale = self.display.scale;
        let physical = |at: Pixels| (f32::from(at) * scale).floor() as i32;
        (physical(position.x), physical(position.y))
    }

    fn mouse_down(&mut self, event: &MouseDownEvent, cx: &mut Context<Self>) {
        let color = self.picture.color(self.pixel(event.position));
        cx.defer(move |cx| {
            Picking::close(cx);
            if let Some(color) = color {
                copy(color, cx);
            }
        });
    }

    /// The glass beside the pointer, on the side that has room for it.
    fn glass(&self, at: Point<Pixels>, theme: &Theme, window: &Window) -> AnyElement {
        let dot_side = self.config.zoom();
        let side = ACROSS as f32 * dot_side;
        let room = window.viewport_size();
        let place = |at: Pixels, room: Pixels, long: f32| match at + px(AWAY + long) <= room {
            true => at + px(AWAY),
            false => at - px(AWAY + long),
        };
        let (picture, (x, y)) = (self.picture.clone(), self.pixel(at));
        let color = picture.color((x, y)).unwrap_or_default();
        let dots = canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                for (row, column) in (0..ACROSS).flat_map(|row| (0..ACROSS).map(move |c| (row, c)))
                {
                    let from = (x + column - ACROSS / 2, y + row - ACROSS / 2);
                    let Some(color) = picture.color(from) else {
                        continue;
                    };
                    let corner = point(px(column as f32 * dot_side), px(row as f32 * dot_side));
                    let dot =
                        gpui::Bounds::new(bounds.origin + corner, size(px(dot_side), px(dot_side)));
                    window.paint_quad(fill(dot, rgb(color)));
                }
            },
        );
        let middle = px((ACROSS / 2) as f32 * dot_side);
        let bright = rgb(color);
        let light = bright.r * 0.3 + bright.g * 0.6 + bright.b * 0.1 > 0.55;
        let mark = div().absolute().top(middle).left(middle).size(px(dot_side));
        let mark = mark.border_2().border_color(match light {
            true => black(),
            false => gpui::white(),
        });
        let colors = theme.colors;
        div()
            .absolute()
            .left(place(at.x, room.width, side + RIM * 2.))
            .top(place(at.y, room.height, side + FOOT + RIM * 2.))
            .w(px(side + RIM * 2. + 2.))
            .p(px(RIM))
            .rounded(theme.shape.medium)
            .border_1()
            .border_color(colors.outline)
            .bg(colors.surface_container)
            .shadow(vec![BoxShadow {
                color: black().opacity(0.4),
                offset: point(px(0.), px(6.)),
                blur_radius: px(20.),
                spread_radius: px(0.),
            }])
            .child(
                div()
                    .relative()
                    .size(px(side))
                    .child(dots.size_full())
                    .child(mark),
            )
            .child(
                div()
                    .h(px(FOOT))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(theme.spacing.small)
                    .font_weight(STRONG)
                    .text_color(colors.on_surface)
                    .child(
                        div()
                            .size(px(14.))
                            .rounded_full()
                            .border_1()
                            .border_color(colors.outline)
                            .bg(rgb(color)),
                    )
                    .child(self.config.format.write(color)),
            )
            .into_any_element()
    }
}

impl Render for PickView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        release_hover(window);
        if !self.focused {
            self.focused = true;
            self.focus.focus(window);
        }
        let theme = *cx.global::<Theme>();
        let glass = { self.pointer }.map(|at| self.glass(at, &theme, window));
        div()
            .id("pick-color")
            .track_focus(&self.focus)
            .size_full()
            .relative()
            .bg(black().opacity(HARDLY))
            .cursor(CursorStyle::Crosshair)
            .font_family(theme.typography.family)
            .on_key_down(cx.listener(|_, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    cx.defer(Picking::close);
                }
            }))
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                this.pointer = Some(event.position);
                cx.notify();
            }))
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                if !hovered {
                    this.pointer = None;
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event, _, cx| this.mouse_down(event, cx)),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|_, _, _, cx| cx.defer(Picking::close)),
            )
            .children(glass)
    }
}
