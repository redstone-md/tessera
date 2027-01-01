// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Buttons of a dock that grow under the pointer, and its neighbors with
//! them, and that leap while their application starts: the options
//! `magnify` and `bounce`.

use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI};
use std::time::{Duration, Instant};

use gpui::{App, Bounds, Global, Pixels, Window, WindowId, point, px};

use crate::motion::{Calm, Spring, SpringSpec};
use crate::platform::{DisplayKey, NativeSurface, ScreenRect, pointer_at, pointer_held};
use crate::surface::headroom_of;

/// How many buttons to each side of the pointer grow with the one under it.
const REACH: f32 = 2.5;

/// The most a button grows.
pub const MOST: f32 = 2.;

/// How long a leap takes, how high it is in parts of a button, and how
/// long an application that opens no window goes on leaping.
const LEAP: Duration = Duration::from_millis(640);
const HEIGHT: f32 = 0.34;
const PATIENCE: Duration = Duration::from_secs(8);

/// How far a button of a dock with these `options` comes to stand out of its
/// place at the most, in parts of its size.
pub fn growth(options: &toml::Table) -> f32 {
    let most = options.get("magnify").and_then(|most| {
        let whole = most.as_integer().map(|whole| whole as f64);
        most.as_float().or(whole)
    });
    let leaps = options.get("bounce").and_then(toml::Value::as_bool);
    let leap = if leaps == Some(true) { HEIGHT } else { 0. };
    most.map_or(0., |most| (most as f32).clamp(1., MOST) - 1.) + leap
}

/// How often it is looked whether the pointer is on the dock: while it is
/// within [`NEAR`] of it, and while it is farther.
const NEAR_LOOK: Duration = Duration::from_millis(40);
pub(super) const FAR_LOOK: Duration = Duration::from_millis(160);

/// How near the window of the dock the pointer is watched closely, in
/// logical pixels.
const NEAR: f32 = 200.;

/// Where a dock is drawn. The window of one that magnifies reaches past its
/// strip, and the pointer goes through it there to what is beneath.
#[derive(Clone, Copy)]
pub struct Ground {
    native: NativeSurface,
    /// The panel, in the window.
    panel: Bounds<Pixels>,
    /// How far the window reaches past the strip.
    headroom: Pixels,
    scale: f32,
}

/// The docks that are open, each in its window, for what stands on them.
#[derive(Default)]
struct Docks(HashMap<WindowId, Ground>);

impl Global for Docks {}

/// Where the panel of a dock is on `display`, if one is shown there.
pub fn dock_on(display: DisplayKey, cx: &App) -> Option<ScreenRect> {
    { cx.try_global::<Docks>()?.0.values() }
        .filter(|ground| ground.native.display() == display)
        .find_map(|ground| ground.place())
}

impl Ground {
    pub(super) fn of(panel: Bounds<Pixels>, window: &Window, cx: &App) -> Option<Self> {
        Some(Self {
            native: NativeSurface::of(window).ok()?,
            panel,
            headroom: headroom_of(window, cx),
            scale: window.scale_factor(),
        })
    }

    /// Has it found by [`dock_on`], in place of where the dock of `window`
    /// was before.
    pub(super) fn tell(self, window: &Window, cx: &mut App) {
        let id = window.window_handle().window_id();
        cx.default_global::<Docks>().0.insert(id, self);
    }

    /// Where the panel is on the screen; `None` once its window is gone.
    fn place(&self) -> Option<ScreenRect> {
        let frame = self.native.frame().ok()?;
        let physical = |logical: Pixels| (f32::from(logical) * self.scale).round() as i32;
        let (left, top) = (self.panel.origin.x, self.panel.origin.y);
        Some(ScreenRect {
            left: frame.left + physical(left),
            top: frame.top + physical(top),
            right: frame.left + physical(left + self.panel.size.width),
            bottom: frame.top + physical(top + self.panel.size.height),
        })
    }

    /// How long the next look at the pointer may wait.
    pub(super) fn pause(self) -> Duration {
        let (Some((x, y)), Ok(frame)) = (pointer_at(), self.native.frame()) else {
            return FAR_LOOK;
        };
        let near = (NEAR * self.scale) as i32;
        let across = (frame.left - near..frame.right + near).contains(&x);
        let down = (frame.top - near..frame.bottom + near).contains(&y);
        if across && down { NEAR_LOOK } else { FAR_LOOK }
    }

    /// Whether the pointer is on the strip, beside the dock or on it.
    fn on_strip(self) -> bool {
        let (Some((x, y)), Ok(frame)) = (pointer_at(), self.native.frame()) else {
            return false;
        };
        let top = frame.top + (f32::from(self.headroom) * self.scale).round() as i32;
        (frame.left..frame.right).contains(&x) && (top..frame.bottom).contains(&y)
    }

    /// Whether the pointer is on the panel, or `grown` pixels above it.
    fn under_pointer(self, grown: Pixels) -> bool {
        let (Some((x, y)), Ok(frame)) = (pointer_at(), self.native.frame()) else {
            return false;
        };
        let logical = |physical: i32| px(physical as f32 / self.scale);
        let mut panel = self.panel;
        panel.origin.y -= grown;
        panel.size.height += grown;
        panel.contains(&point(logical(x - frame.left), logical(y - frame.top)))
    }

    /// Lets the pointer through past the strip, where it is not held down,
    /// and says whether it is on the panel.
    pub(super) fn guard(self, swollen: bool, size: Pixels) -> bool {
        let here = self.under_pointer(if swollen { size } else { px(0.) });
        if !pointer_held() {
            self.native.let_through(!here && !self.on_strip());
        }
        here
    }
}

/// Where the pointer is over a dock that magnifies.
pub(super) struct Magnifier {
    /// How large the button under the pointer is.
    most: f32,
    /// Whether the dock is where its buttons can grow: at the bottom.
    low: bool,
    /// Along the dock; where it was last once it left.
    pointer: Pixels,
    /// 0 while the pointer is elsewhere, 1 while it is on the dock.
    swell: Spring,
}

impl Magnifier {
    pub(super) fn new(most: f32, motion: SpringSpec) -> Self {
        Self {
            most,
            low: true,
            pointer: px(0.),
            swell: Spring::new(motion, 0.),
        }
    }

    /// Takes in whether the dock is at the bottom of its display.
    pub(super) fn stand(&mut self, low: bool) {
        self.low = low;
    }

    pub(super) fn is_on(&self) -> bool {
        self.low && self.most > 1. && Calm::now() == Calm::Full
    }

    /// Takes in where the pointer is, or that it is not on the dock, and
    /// says whether that changes how the dock is drawn.
    pub(super) fn follow(&mut self, pointer: Option<Pixels>) -> bool {
        if !self.is_on() {
            return false;
        }
        let target = if pointer.is_some() { 1. } else { 0. };
        let moved = pointer.is_some_and(|pointer| pointer != self.pointer);
        let changed = moved || self.swell.target() != target;
        self.swell.animate_to(target);
        self.pointer = pointer.unwrap_or(self.pointer);
        changed
    }

    /// Whether the pointer is on the dock.
    pub(super) fn is_swollen(&self) -> bool {
        self.swell.target() > 0.
    }

    /// How far the button under the pointer stands out of its place once it
    /// has grown, of buttons `size` large.
    pub(super) fn grown(&self, size: Pixels) -> Pixels {
        match self.is_on() {
            true => size * (self.most - 1.),
            false => px(0.),
        }
    }

    /// How many times its size the button drawn last at `bounds` has.
    pub(super) fn scale(
        &mut self,
        bounds: Option<Bounds<Pixels>>,
        size: Pixels,
        window: &Window,
    ) -> f32 {
        let swell = self.swell.value(window).clamp(0., 1.);
        let Some(bounds) = bounds.filter(|_| swell > 0. && self.is_on()) else {
            return 1.;
        };
        let middle = bounds.origin.x + bounds.size.width / 2.;
        let far = f32::from(self.pointer - middle).abs() / (f32::from(size).max(1.) * REACH);
        1. + (self.most - 1.) * swell * falloff(far)
    }
}

/// How much of the growth a button has `far` from the pointer, in parts of
/// the reach.
fn falloff(far: f32) -> f32 {
    (far.min(1.) * FRAC_PI_2).cos().powi(2)
}

/// How high the button of an application is that started at `since`, in
/// parts of its size; `None` once it has leapt long enough.
pub(super) fn leap(since: Instant) -> Option<f32> {
    let spent = since.elapsed();
    (spent < PATIENCE && Calm::now() == Calm::Full).then(|| {
        let phase = (spent.as_secs_f32() / LEAP.as_secs_f32()).fract();
        (phase * PI).sin() * HEIGHT
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_growth_falls_off_to_nothing_at_the_end_of_the_reach() {
        assert_eq!(falloff(0.), 1.);
        assert!(falloff(0.3) > falloff(0.6));
        assert!(falloff(1.) < 0.001);
        assert!(falloff(7.) < 0.001);
    }
}
