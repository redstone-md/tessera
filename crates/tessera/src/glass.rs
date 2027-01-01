// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Glass: panels that what lies behind them shines through, as if they were
//! of frosted glass. Windows blurs only behind whole windows, so a panel is
//! painted with a soft picture of what is there. For a popup that is what
//! the screen showed when it opened ([`look_behind`]); anything that stays
//! shows the part of the wallpaper it stands over, as Mica does.
//!
//! A theme turns it on with `[glass]`.

mod clear;
mod rim;
mod soft;

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use gpui::{
    AnyElement, App, AsyncApp, BorrowAppContext, Bounds, Corners, Div, Element, Global, Hsla,
    IntoElement, ParentElement, Pixels, RenderImage, Styled, Window, WindowId, canvas, div, fill,
    white,
};

use crate::platform::{
    DisplayKey, NativeSurface, ScreenRect, ShellThread, SystemWallpaper, copy_screen,
};
use crate::theme::Theme;
use crate::theme_scope::ThemeScope;
use crate::wallpaper::Wallpaper;
pub use clear::Clear;
use clear::Veil;
pub use rim::rim_ring;
use soft::Soft;

/// How often it is looked whether the wallpaper changed.
const LOOK: Duration = Duration::from_secs(2);

/// How many parts of the wallpaper are kept made.
const KEPT: usize = 48;

/// How much of the color of a panel is over the wallpaper where Tessera
/// does not know the wallpaper, and what is behind shows as it is.
const UNKNOWN: f32 = 0.86;

/// How strong the light along the rim is.
const RIM: f32 = 0.28;

/// From how light a wallpaper on, from 0 to 1, what stands on it is black.
const LIGHT: f32 = 0.62;

/// What the soft picture of a display was made of.
#[derive(Clone, PartialEq)]
enum Origin {
    Still(gpui::ImageId),
    File(PathBuf, Option<SystemTime>),
}

/// The wallpaper of one display.
struct Behind {
    frame: ScreenRect,
    origin: Option<Origin>,
    soft: Option<Arc<Soft>>,
}

/// What the screen showed behind a window when it opened.
struct Seen {
    /// Counts the pictures, so that no part of an earlier one is taken.
    number: u64,
    frame: ScreenRect,
    soft: Arc<Soft>,
}

/// What a part is of.
#[derive(Clone, Copy, PartialEq)]
enum Source {
    Wallpaper(DisplayKey),
    Screen(u64),
}

type PartKey = (Source, [i32; 4]);

/// A part that was painted, and how light it is, from 0 to 1.
#[derive(Clone)]
struct Part {
    image: Arc<RenderImage>,
    light: f32,
}

/// The soft wallpapers, and the parts of them that were painted last.
#[derive(Default)]
struct Glass {
    behind: HashMap<DisplayKey, Behind>,
    seen: HashMap<WindowId, Seen>,
    looks: u64,
    parts: VecDeque<(PartKey, Part)>,
    watching: bool,
}

impl Global for Glass {}

impl Glass {
    /// The soft wallpaper of `display`, once it is made; asking for it has
    /// it made and followed.
    fn behind(display: DisplayKey, frame: ScreenRect, cx: &mut App) -> Option<Arc<Soft>> {
        cx.default_global::<Self>();
        cx.update_global(|this: &mut Self, cx| {
            let behind = this.behind.entry(display).or_insert(Behind {
                frame,
                origin: None,
                soft: None,
            });
            behind.frame = frame;
            let soft = behind.soft.clone();
            if !this.watching {
                this.watching = true;
                Self::watch(cx);
            }
            soft
        })
    }

    /// What lies behind `window`, with the frame it covers.
    fn of(
        window: &Window,
        display: DisplayKey,
        frame: ScreenRect,
        cx: &mut App,
    ) -> Option<(Source, ScreenRect, Arc<Soft>)> {
        let id = window.window_handle().window_id();
        let seen = { cx.try_global::<Self>() }.and_then(|this| this.seen.get(&id));
        if let Some(seen) = seen {
            return Some((Source::Screen(seen.number), seen.frame, seen.soft.clone()));
        }
        let soft = Self::behind(display, frame, cx)?;
        Some((Source::Wallpaper(display), frame, soft))
    }

    /// The part at `part`, in physical pixels of the desktop, of what lies
    /// behind `window`.
    fn part(
        display: DisplayKey,
        frame: ScreenRect,
        part: ScreenRect,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Part> {
        let (source, frame, soft) = Self::of(window, display, frame, cx)?;
        let (found, old) = cx.update_global(|this: &mut Self, _| {
            let key = (source, [part.left, part.top, part.right, part.bottom]);
            if let Some(at) = this.parts.iter().position(|(kept, _)| *kept == key) {
                let found = this.parts[at].1.clone();
                // The part used last is the one dropped last.
                this.parts.make_contiguous()[at..].rotate_left(1);
                return (found, None);
            }
            let found = Part {
                image: Arc::new(soft.part(frame, part)),
                light: soft.light(frame, part),
            };
            this.parts.push_back((key, found.clone()));
            let old = (this.parts.len() > KEPT).then(|| this.parts.pop_front());
            (found, old.flatten())
        });
        if let Some((_, old)) = old {
            cx.drop_image(old.image, Some(window));
        }
        Some(found)
    }

    /// Follows the wallpaper from now on.
    fn watch(cx: &mut App) {
        cx.spawn(async move |cx: &mut AsyncApp| {
            loop {
                if Self::look(cx).await.is_err() {
                    break;
                }
                cx.background_executor().timer(LOOK).await;
            }
        })
        .detach();
    }

    /// Makes the soft pictures of the displays whose wallpaper changed.
    async fn look(cx: &mut AsyncApp) -> anyhow::Result<()> {
        let displays: Vec<_> = cx.update(|cx| {
            let on = cx.global::<Theme>().is_glass();
            let behind = on.then(|| cx.global::<Self>().behind.iter());
            { behind.into_iter().flatten() }
                .map(|(key, behind)| (*key, behind.frame, behind.origin.clone()))
                .collect()
        })?;
        let mut system = None;
        for (display, frame, before) in displays {
            let still = cx.update(|cx| Wallpaper::picture_of(display, cx))?;
            let (origin, soft) = match still {
                Some(still) if before == Some(Origin::Still(still.id)) => continue,
                Some(still) => {
                    let origin = Origin::Still(still.id);
                    let made = { cx.background_executor() }.spawn(async move { Soft::of(&still) });
                    (Some(origin), made.await)
                }
                None => {
                    if system.is_none() {
                        let read = ShellThread::call(move || SystemWallpaper::read(&[frame]));
                        system = read.recv().await.ok();
                    }
                    let file = system.as_ref().and_then(|system| system.picture_of(frame));
                    let file = file.map(PathBuf::from);
                    let written = { file.as_ref() }
                        .and_then(|file| std::fs::metadata(file).ok()?.modified().ok());
                    let origin = file.clone().map(|file| Origin::File(file, written));
                    if origin == before {
                        continue;
                    }
                    let made = { cx.background_executor() }
                        .spawn(async move { Soft::read(&file?, frame) });
                    (origin, made.await)
                }
            };
            cx.update(|cx| {
                let this = cx.global_mut::<Self>();
                if let Some(behind) = this.behind.get_mut(&display) {
                    behind.origin = origin;
                    behind.soft = soft.map(Arc::new);
                }
                for (_, part) in std::mem::take(&mut this.parts) {
                    cx.drop_image(part.image, None);
                }
                cx.refresh_windows();
            })?;
        }
        Ok(())
    }
}

/// Where the glass at `bounds` of `window` is on the desktop, in physical
/// pixels, with the frame of its display.
fn place_of(
    window: &Window,
    bounds: Bounds<Pixels>,
) -> Option<(DisplayKey, ScreenRect, ScreenRect)> {
    let scale = window.scale_factor();
    let native = NativeSurface::of(window).ok()?;
    let (at, frame) = (native.frame().ok()?, native.display_frame().ok()?);
    let physical = |length: Pixels| (f32::from(length) * scale).round() as i32;
    let left = at.left + physical(bounds.origin.x);
    let top = at.top + physical(bounds.origin.y);
    let part = ScreenRect {
        left,
        top,
        right: left + physical(bounds.size.width),
        bottom: top + physical(bounds.size.height),
    };
    Some((native.display(), frame, part))
}

/// Has the glass of `window`, about to be shown at `frame`, show what the
/// screen shows there now.
pub fn look_behind(window: &Window, frame: ScreenRect, cx: &mut App) {
    if !cx.global::<Theme>().is_glass() {
        return;
    }
    let soft = match copy_screen(frame) {
        Ok(pixels) => Soft::near(pixels, frame, window.scale_factor()),
        Err(error) => {
            report!("what is behind a popup is not known: {error:#}");
            None
        }
    };
    let id = window.window_handle().window_id();
    let this = cx.default_global::<Glass>();
    this.looks += 1;
    let number = this.looks;
    let seen = soft.map(|soft| Seen {
        number,
        frame,
        soft: Arc::new(soft),
    });
    match seen {
        Some(seen) => this.seen.insert(id, seen),
        None => this.seen.remove(&id),
    };
}

/// Forgets what was behind `window`, which closes or is to show something
/// else.
pub fn forget_behind(window: &Window, cx: &mut App) {
    let id = window.window_handle().window_id();
    if cx.has_global::<Glass>() {
        cx.global_mut::<Glass>().seen.remove(&id);
    }
}

/// How light what lies behind `window` is, from 0 to 1, where it is known.
fn light_behind(window: &Window, cx: &mut App) -> Option<f32> {
    let whole = Bounds {
        origin: gpui::Point::default(),
        size: window.viewport_size(),
    };
    let (display, frame, part) = place_of(window, whole)?;
    let (_, frame, soft) = Glass::of(window, display, frame, cx)?;
    Some(soft.light(frame, part))
}

/// The theme of a bar without a ground of its own, drawn in the whole of
/// `window`: with the ink that is read on the wallpaper behind it. The
/// theme itself where the wallpaper is not known.
pub fn on_wallpaper(theme: &Theme, window: &Window, cx: &mut App) -> Theme {
    match light_behind(window, cx) {
        Some(light) => theme.inked(light < LIGHT),
        None => *theme,
    }
}

/// Paints glass at `bounds` of `window` with `veil` over what is behind.
fn paint(bounds: Bounds<Pixels>, radius: Pixels, veil: Veil, window: &mut Window, cx: &mut App) {
    let behind = place_of(window, bounds)
        .and_then(|(display, frame, part)| Glass::part(display, frame, part, window, cx));
    let corners = Corners::all(radius);
    let tint = match &behind {
        Some(part) => veil.over(part.light),
        None => veil.over(1.).alpha(UNKNOWN),
    };
    if let Some(Part { image, .. }) = behind {
        window.paint_image(bounds, corners, image, 0, false).ok();
    }
    window.paint_quad(fill(bounds, tint).corner_radii(corners));
}

/// A layer of glass with `veil` over what is behind, for a panel with
/// corners of `radius`.
fn layer(veil: Veil, radius: Pixels) -> Div {
    let painted = canvas(
        |_, _, _| {},
        move |bounds, (), window, cx| paint(bounds, radius, veil, window, cx),
    );
    let layer = div().absolute().top_0().left_0().size_full();
    layer.child(painted.size_full())
}

/// What a panel of `theme` with corners of `radius` stands on, to be the
/// first child of the panel, which then has no background of its own.
pub fn ground(theme: &Theme, radius: Pixels) -> Div {
    let color = theme.colors.surface_container;
    layer(Veil::Flat(color.opacity(theme.glass.opacity)), radius)
}

/// The soft wallpaper behind a view that covers its display, `strength` of
/// it under the color of the panels of `theme`.
pub fn backdrop(theme: &Theme, strength: f32) -> Div {
    let mut theme = *theme;
    theme.glass.opacity = strength;
    ground(&theme, Pixels::ZERO)
}

/// The light along the rim of a glass panel.
pub fn rim() -> Hsla {
    white().opacity(RIM)
}

/// `panel` on the glass of `theme`, or on its color where it has none.
pub fn on_glass<P: ParentElement + Styled>(panel: P, theme: &Theme, radius: Pixels) -> P {
    match theme.is_glass() {
        true => panel.child(ground(theme, radius)),
        false => panel.bg(theme.colors.surface_container),
    }
}

/// `child` drawn as what lies on glass is: see [`Theme::on_glass`].
pub fn scope(theme: &Theme, child: impl Element) -> AnyElement {
    match theme.is_glass() {
        true => ThemeScope {
            theme: theme.within_panel(),
            child: child.into_any_element(),
        }
        .into_any_element(),
        false => child.into_any_element(),
    }
}
