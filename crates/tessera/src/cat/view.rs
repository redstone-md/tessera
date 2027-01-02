// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The window of the cat.

use std::time::{Duration, Instant, SystemTime};

use gpui::{
    App, AppContext, AsyncApp, Bounds, Context, Hsla, InteractiveElement, IntoElement,
    ParentElement, Render, Rgba, StatefulInteractiveElement, Styled, WeakEntity, Window,
    WindowHandle, canvas, div, fill, point, px, rgb, size,
};

use super::frames::{HEART, HEIGHT, WIDTH};
use super::life::Life;
use super::{CatConfig, Fur};
use crate::modules::windows::magnify::dock_on;
use crate::platform::{NativeSurface, ScreenRect};
use crate::popup::floating_window;
use crate::surface::give_way_over_bars;

/// The dots over the cat that its heart rises in.
const ROOM: usize = 9;

/// The part of the width of the display the cat walks in, in its middle.
const WAY: f32 = 0.4;

/// How often it is looked where the dock is.
const LOOK: Duration = Duration::from_secs(1);

pub(super) struct CatView {
    config: CatConfig,
    native: Option<NativeSurface>,
    life: Life,
    /// Where the window is, so that it is not put there again.
    placed: Option<ScreenRect>,
}

/// The colors of the outline, the fur, its stripes and its white parts.
fn coat(fur: Fur) -> [Rgba; 4] {
    match fur {
        Fur::Ginger => [0x4a2c20, 0xf0a054, 0xce7634, 0xfff6e8],
        Fur::Gray => [0x2c3038, 0x9aa3b0, 0x737c8a, 0xf2f5f8],
        Fur::Black => [0x14151a, 0x3c3f4a, 0x2c2e37, 0xe8e9ee],
        Fur::White => [0x5a5560, 0xfaf7f2, 0xdcd6d0, 0xffffff],
    }
    .map(rgb)
}

/// The color of the dot `sign`; nothing where there is none.
fn color_of(sign: u8, fur: Fur) -> Option<Hsla> {
    let [outline, coat, stripe, white] = coat(fur);
    let color = match sign {
        b'#' => outline,
        b'o' => coat,
        b'-' => stripe,
        b'w' => white,
        b'p' => rgb(0xf49696),
        b'b' => rgb(0x4f8fd8),
        b'f' => rgb(0xb5713c),
        b'e' if fur == Fur::Black => rgb(0xf2c94c),
        b'e' => rgb(0x281e1e),
        _ => return None,
    };
    Some(color.into())
}

/// What the cat walks on, on the lower side of what is answered: the panel
/// of `dock` while that is shown, else the middle of what the bars leave,
/// `area` of the whole `display`.
fn way_on(area: ScreenRect, display: ScreenRect, dock: Option<ScreenRect>) -> ScreenRect {
    // A dock that hides is moved out of the display.
    let shown = dock.filter(|dock| dock.bottom <= display.bottom);
    shown.map_or_else(
        || {
            let aside = ((area.right - area.left) as f32 * (1. - WAY) / 2.) as i32;
            ScreenRect {
                left: area.left + aside,
                right: area.right - aside,
                ..area
            }
        },
        |dock| ScreenRect {
            top: area.top,
            bottom: dock.top,
            ..dock
        },
    )
}

impl CatView {
    pub(super) fn open(config: CatConfig, cx: &mut App) -> anyhow::Result<WindowHandle<Self>> {
        let display = cx.primary_display();
        let rough = Bounds {
            origin: display
                .as_ref()
                .map(|display| display.bounds().origin)
                .unwrap_or_default(),
            size: size(WIDTH, HEIGHT + ROOM).map(|dots| px(dots as f32 * config.size())),
        };
        let id = display.map(|display| display.id());
        cx.open_window(floating_window(rough, id, false), |window, cx| {
            let native = NativeSurface::of(window).and_then(|native| {
                native.adopt_as_shell_surface()?;
                Ok(native)
            });
            let native = native.map_err(|error| report!("the cat has no window: {error:#}"));
            cx.new(|cx| Self::new(config, native.ok(), window.scale_factor(), cx))
        })
    }

    fn new(
        config: CatConfig,
        native: Option<NativeSurface>,
        scale: f32,
        cx: &mut Context<Self>,
    ) -> Self {
        if let Some(native) = native {
            give_way_over_bars(native, cx);
        }
        let seed = { SystemTime::now().duration_since(SystemTime::UNIX_EPOCH) }
            .map_or(1, |since| since.as_nanos() as u64);
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let mut looked: Option<(Instant, ScreenRect)> = None;
            let mut last = Instant::now();
            loop {
                if looked.is_none_or(|(at, _)| at.elapsed() >= LOOK) {
                    let way = native.and_then(|native| {
                        let display = native.display();
                        let dock = cx.update(|cx| dock_on(display, cx)).ok().flatten();
                        Some(way_on(
                            display.work_area()?,
                            native.display_frame().ok()?,
                            dock,
                        ))
                    });
                    looked = way.map(|way| (Instant::now(), way));
                }
                let passed = last.elapsed().min(LOOK);
                last = Instant::now();
                let wait = this.update(cx, |this, cx| {
                    let before = (this.life.frame(), this.life.gladness());
                    this.life.pass(passed);
                    if let Some((_, area)) = looked {
                        this.stand(area, scale);
                    }
                    if before != (this.life.frame(), this.life.gladness()) {
                        cx.notify();
                    }
                    this.life.wait()
                });
                match wait {
                    Ok(wait) => cx.background_executor().timer(wait).await,
                    Err(_) => break,
                }
            }
        })
        .detach();
        Self {
            config,
            native,
            life: Life::new(config.still, seed),
            placed: None,
        }
    }

    pub(super) fn feed(&mut self, cx: &mut Context<Self>) {
        self.life.feed();
        cx.notify();
    }

    /// The side of a dot in whole physical pixels, so that the dots meet.
    fn dot(&self, scale: f32) -> i32 {
        ((self.config.size() * scale).round() as i32).max(1)
    }

    /// Puts the window where the cat is, on the lower side of `ground`.
    fn stand(&mut self, ground: ScreenRect, scale: f32) {
        let dot = self.dot(scale);
        let (width, height) = (WIDTH as i32 * dot, (HEIGHT + ROOM) as i32 * dot);
        let whole = (ground.right - ground.left) as f32;
        let way = (whole - width as f32).max(0.);
        self.life.set_way(way / dot as f32);
        let from = ground.left + ((whole - way - width as f32) / 2.) as i32;
        let left = from + (self.life.place() * dot as f32).round() as i32;
        let bottom = ground.bottom;
        let frame = ScreenRect {
            left,
            top: bottom - height,
            right: left + width,
            bottom,
        };
        if self.placed == Some(frame) {
            return;
        }
        let Some(native) = self.native else {
            return;
        };
        if let Err(error) = native.place(frame) {
            report!("the cat cannot move: {error:#}");
        } else if self.placed.is_none() {
            native.reveal(false);
        }
        self.placed = Some(frame);
    }
}

impl Render for CatView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (frame, left) = (self.life.frame(), self.life.looks_left);
        let (fur, glad) = (self.config.fur, self.life.gladness());
        let scale = window.scale_factor();
        let dot = px(self.dot(scale) as f32 / scale);
        let drawn = canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                let mut square = |column: f32, row: f32, color: Hsla| {
                    let at = bounds.origin + point(dot * column, dot * row);
                    window.paint_quad(fill(Bounds::new(at, size(dot, dot)), color));
                };
                for (row, signs) in frame.iter().enumerate() {
                    for (column, sign) in signs.bytes().enumerate() {
                        let column = if left { WIDTH - 1 - column } else { column };
                        if let Some(color) = color_of(sign, fur) {
                            square(column as f32, (row + ROOM) as f32, color);
                        }
                    }
                }
                // The heart rises and fades.
                let Some(passed) = glad else {
                    return;
                };
                let color = Hsla::from(rgb(0xf0506e)).opacity(1. - passed * passed);
                let up = ((1. - passed) * (ROOM - HEART.len()) as f32).round();
                for (row, signs) in HEART.iter().enumerate() {
                    for (column, _) in signs.bytes().enumerate().filter(|(_, sign)| *sign == b'#') {
                        square((column + 4) as f32, row as f32 + up, color);
                    }
                }
            },
        );
        div()
            .id("cat")
            .size_full()
            .cursor_pointer()
            .on_click(cx.listener(|this, _, _, cx| {
                this.life.stroke();
                cx.notify();
            }))
            .child(drawn.size_full())
    }
}
