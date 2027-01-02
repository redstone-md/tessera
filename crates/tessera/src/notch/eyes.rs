// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Two eyes for a pill with nothing to show: they look at the pointer and
//! blink now and then.

use std::time::{Duration, Instant};

use gpui::{
    AsyncApp, Context, Hsla, IntoElement, ParentElement, Render, Styled, WeakEntity, Window, black,
    div, px,
};

use crate::platform::{NativeSurface, pointer_at};

/// How wide both are together.
pub(super) const WIDTH: f32 = WIDE * 2. + APART;

const WIDE: f32 = 13.;
const HIGH: f32 = 15.;
const APART: f32 = 4.;
const PUPIL: f32 = 6.;

/// How often the pointer is looked for, and how far it is off where the
/// pupils are at the rim, in physical pixels.
const INTERVAL: Duration = Duration::from_millis(90);
const FAR: f32 = 500.;

/// How long they are open between two blinks, and closed.
const OPEN: Duration = Duration::from_millis(5200);
const CLOSED: Duration = Duration::from_millis(140);

/// How far the pupils are off the middle, in logical pixels.
type Gaze = (i8, i8);

/// The gaze toward something `across` and `down` from the eyes.
fn gaze(across: f32, down: f32) -> Gaze {
    let far = across.hypot(down);
    if far < 1. {
        return (0, 0);
    }
    let share = (far / FAR).min(1.).sqrt();
    let most = ((WIDE - PUPIL) / 2. - 1., (HIGH - PUPIL) / 2. - 1.);
    let step = |part: f32, most: f32| (part / far * share * most).round() as i8;
    (step(across, most.0), step(down, most.1))
}

pub(super) struct Eyes {
    color: Hsla,
    gaze: Gaze,
    closed: bool,
}

impl Eyes {
    pub(super) fn new(color: Hsla, native: Option<NativeSurface>, cx: &mut Context<Self>) -> Self {
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let born = Instant::now();
            loop {
                cx.background_executor().timer(INTERVAL).await;
                let screen = native.and_then(|native| native.display_frame().ok());
                let gaze = { pointer_at().zip(screen) }.map_or((0, 0), |((x, y), screen)| {
                    let middle = (screen.left + screen.right) as f32 / 2.;
                    gaze(x as f32 - middle, (y - screen.top) as f32)
                });
                let through = born.elapsed().as_millis() % (OPEN + CLOSED).as_millis();
                let closed = through >= OPEN.as_millis();
                let seen = this.update(cx, |this, cx| {
                    if (this.gaze, this.closed) != (gaze, closed) {
                        (this.gaze, this.closed) = (gaze, closed);
                        cx.notify();
                    }
                });
                if seen.is_err() {
                    break;
                }
            }
        })
        .detach();
        Self {
            color,
            gaze: (0, 0),
            closed: false,
        }
    }
}

impl Render for Eyes {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (across, down) = self.gaze;
        let high = if self.closed { 2. } else { HIGH };
        let eye = || {
            let pupil = (!self.closed).then(|| {
                div()
                    .absolute()
                    .left(px((WIDE - PUPIL) / 2. + f32::from(across)))
                    .top(px((HIGH - PUPIL) / 2. + f32::from(down)))
                    .size(px(PUPIL))
                    .rounded_full()
                    .bg(black())
            });
            div()
                .relative()
                .w(px(WIDE))
                .h(px(high))
                .rounded_full()
                .bg(self.color)
                .children(pupil)
        };
        div()
            .flex_none()
            .w(px(WIDTH))
            .h(px(HIGH))
            .flex()
            .items_center()
            .gap(px(APART))
            .child(eye())
            .child(eye())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_eyes_look_toward_the_pointer_and_keep_their_pupils() {
        assert_eq!(gaze(0., 0.), (0, 0));
        let (across, down) = gaze(900., 0.);
        assert!(across > 0 && down == 0);
        let (across, down) = gaze(-4000., 3000.);
        assert!(across < 0 && down > 0);
        assert!(f32::from(across).abs() <= (WIDE - PUPIL) / 2.);
    }
}
