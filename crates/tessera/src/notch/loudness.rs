// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Bars that move with the music: the last few readings of how loud the
//! default output is.

use std::time::{Duration, Instant};

use gpui::{
    AsyncApp, Context, Hsla, IntoElement, ParentElement, Pixels, Render, Styled, WeakEntity,
    Window, div, px,
};

use crate::platform::LoudnessMeter;
use crate::theme::Theme;

/// How often the loudness is read while something plays.
const INTERVAL: Duration = Duration::from_millis(70);

/// How often the meter is asked for anew, as another output may have
/// become the default one.
const RENEW: Duration = Duration::from_secs(5);

const BARS: usize = 5;
const BAR_WIDTH: Pixels = px(3.);
const HEIGHT: f32 = 14.;

/// How much of the loudness before is left at the next reading, so that
/// the bars fall rather than flicker.
const FALL: f32 = 0.72;

#[derive(Default)]
pub(super) struct Loudness {
    levels: [f32; BARS],
    /// Whether something plays; nothing is read otherwise.
    playing: bool,
    reading: bool,
    /// Whether the microphone is read rather than what plays.
    hears: bool,
}

impl Loudness {
    /// The bars of the microphone.
    pub(super) fn of_voice() -> Self {
        Self {
            hears: true,
            ..Self::default()
        }
    }

    pub(super) fn set_playing(&mut self, playing: bool, cx: &mut Context<Self>) {
        self.playing = playing;
        if playing && !self.reading {
            self.reading = true;
            self.read(cx);
        }
    }

    fn read(&self, cx: &mut Context<Self>) {
        let hears = self.hears;
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let mut meter: Option<(LoudnessMeter, Instant)> = None;
            loop {
                if { meter.as_ref() }.is_none_or(|(_, since)| since.elapsed() >= RENEW) {
                    let fresh = match hears {
                        true => LoudnessMeter::of_default_input(),
                        false => LoudnessMeter::of_default_output(),
                    }
                    .ok();
                    meter = fresh.map(|meter| (meter, Instant::now()));
                }
                let peak = { meter.as_ref() }.and_then(|(meter, _)| meter.peak().ok());
                let on = this.update(cx, |this, cx| {
                    this.push(if this.playing { peak.unwrap_or(0.) } else { 0. });
                    cx.notify();
                    // The bars come to rest before the reading ends.
                    this.reading = this.playing || this.levels.iter().any(|&level| level > 0.02);
                    this.reading
                });
                match on {
                    Ok(true) => cx.background_executor().timer(INTERVAL).await,
                    _ => break,
                }
            }
        })
        .detach();
    }

    fn push(&mut self, peak: f32) {
        let last = self.levels[BARS - 1] * FALL;
        self.levels.rotate_left(1);
        // Loudness is heard by its root rather than by the height of the
        // wave.
        self.levels[BARS - 1] = peak.clamp(0., 1.).sqrt().max(last);
    }
}

impl Render for Loudness {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let color: Hsla = cx.global::<Theme>().colors.primary;
        div()
            .flex_none()
            .h(px(HEIGHT))
            .flex()
            .items_center()
            .gap(px(2.))
            .children(self.levels.map(|level| {
                let height = px(f32::from(BAR_WIDTH) + (HEIGHT - f32::from(BAR_WIDTH)) * level);
                div()
                    .w(BAR_WIDTH)
                    .h(height)
                    .rounded(BAR_WIDTH / 2.)
                    .bg(color)
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bars_fall_slowly_after_a_loud_moment() {
        let mut loudness = Loudness::default();
        loudness.push(1.);
        loudness.push(0.);
        assert_eq!(loudness.levels[BARS - 2], 1.);
        assert_eq!(loudness.levels[BARS - 1], FALL);
    }
}
