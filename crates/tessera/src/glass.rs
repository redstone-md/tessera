// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Glass: panels the wallpaper shines through, as if they were of frosted
//! glass. What lies behind a panel is not known to Tessera, and Windows
//! blurs it only behind whole windows, so the panel is painted with the
//! part of the wallpaper it stands over, made soft; over another window it
//! still shows the wallpaper, as Mica does.
//!
//! A theme turns it on with `[glass]`.

mod soft;

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use gpui::{
    AnyElement, App, AsyncApp, BorrowAppContext, Bounds, Corners, Div, Element, Global, Hsla,
    IntoElement, ParentElement, Pixels, RenderImage, Styled, Window, canvas, div, fill, white,
};

use crate::platform::{DisplayKey, NativeSurface, ScreenRect, ShellThread, SystemWallpaper};
use crate::theme::Theme;
use crate::theme_scope::ThemeScope;
use crate::wallpaper::Wallpaper;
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

type PartKey = (DisplayKey, [i32; 4]);

/// The soft wallpapers, and the parts of them that were painted last.
#[derive(Default)]
struct Glass {
    behind: HashMap<DisplayKey, Behind>,
    parts: VecDeque<(PartKey, Arc<RenderImage>)>,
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

    /// The part of the wallpaper of `display` at `part`, in physical
    /// pixels of the desktop.
    fn part(
        display: DisplayKey,
        frame: ScreenRect,
        part: ScreenRect,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Arc<RenderImage>> {
        let soft = Self::behind(display, frame, cx)?;
        let (found, old) = cx.update_global(|this: &mut Self, _| {
            let key = (display, [part.left, part.top, part.right, part.bottom]);
            if let Some(at) = this.parts.iter().position(|(kept, _)| *kept == key) {
                let image = this.parts[at].1.clone();
                // The part used last is the one dropped last.
                this.parts.make_contiguous()[at..].rotate_left(1);
                return (image, None);
            }
            let image = Arc::new(soft.part(frame, part));
            this.parts.push_back((key, image.clone()));
            let old = (this.parts.len() > KEPT).then(|| this.parts.pop_front());
            (image, old.flatten())
        });
        if let Some((_, old)) = old {
            cx.drop_image(old, Some(window));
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
                for (_, image) in std::mem::take(&mut this.parts) {
                    cx.drop_image(image, None);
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

/// The theme of a bar without a ground of its own, drawn in the whole of
/// `window`: with the ink that is read on the wallpaper behind it. The
/// theme itself where the wallpaper is not known.
pub fn on_wallpaper(theme: &Theme, window: &Window, cx: &mut App) -> Theme {
    let whole = Bounds {
        origin: gpui::Point::default(),
        size: window.viewport_size(),
    };
    let soft = place_of(window, whole).and_then(|(display, frame, part)| {
        let soft = Glass::behind(display, frame, cx)?;
        Some(soft.light(frame, part))
    });
    match soft {
        Some(light) => theme.inked(light < LIGHT),
        None => *theme,
    }
}

/// Paints the glass of `theme` at `bounds` of `window`.
fn paint(bounds: Bounds<Pixels>, radius: Pixels, theme: &Theme, window: &mut Window, cx: &mut App) {
    let image = place_of(window, bounds)
        .and_then(|(display, frame, part)| Glass::part(display, frame, part, window, cx));
    let corners = Corners::all(radius);
    let strength = match &image {
        Some(_) => theme.glass.opacity,
        None => theme.glass.opacity.max(UNKNOWN),
    };
    if let Some(image) = image {
        window.paint_image(bounds, corners, image, 0, false).ok();
    }
    let tint = theme.colors.surface_container.opacity(strength);
    window.paint_quad(fill(bounds, tint).corner_radii(corners));
}

/// What a panel of `theme` with corners of `radius` stands on, to be the
/// first child of the panel, which then has no background of its own.
pub fn ground(theme: &Theme, radius: Pixels) -> Div {
    let theme = *theme;
    let painted = canvas(
        |_, _, _| {},
        move |bounds, (), window, cx| paint(bounds, radius, &theme, window, cx),
    );
    let layer = div().absolute().top_0().left_0().size_full();
    layer.child(painted.size_full())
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
