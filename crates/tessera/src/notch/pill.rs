// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The pill at the top edge, in a window of its own.

use std::rc::Rc;

use chrono::Local;
use gpui::{
    AnyElement, App, AppContext, Context, Entity, InteractiveElement, IntoElement, ObjectFit,
    ParentElement, PlatformDisplay, Render, StatefulInteractiveElement, Styled, StyledImage,
    Subscription, Window, WindowHandle, div, img, px,
};

use super::loudness::Loudness;
use super::{Notch, POPUP};
use crate::i18n::Language;
use crate::modules::call::Calls;
use crate::modules::clock::follow_minutes;
use crate::modules::media::Player;
use crate::modules::timer::{Timer, written};
use crate::motion::Spring;
use crate::platform::{NativeSurface, ScreenRect};
use crate::popup::{PopupAnchor, Popups, floating_window};
use crate::surface::give_way;
use crate::theme::Theme;
use crate::theme_scope::ThemeScope;
use crate::ui::{STRONG, icon, one_line};

/// The height of the pill, and its width by what it shows.
pub const HEIGHT: f32 = 32.;
pub const IDLE_WIDTH: f32 = 120.;
const MUSIC_WIDTH: f32 = 290.;
/// What a timer and the sign of the microphone add.
const TIMER_WIDTH: f32 = 64.;
const CALL_WIDTH: f32 = 28.;

const ICON_NOTE: &str = "\u{ec4f}";
const ICON_MICROPHONE: &str = "\u{e720}";

pub(super) struct Pill {
    native: Option<NativeSurface>,
    player: Entity<Player>,
    timer: Entity<Timer>,
    calls: Entity<Calls>,
    loudness: Option<Entity<Loudness>>,
    width: Spring,
    /// The width the window has now, as wide as the pill gets on its way.
    placed: f32,
    _changes: [Subscription; 3],
}

/// The frame of a window `width` logical pixels wide at the middle of the
/// top of `screen`.
fn frame(screen: ScreenRect, scale: f32, width: f32) -> ScreenRect {
    let physical = |length: f32| (length * scale).round() as i32;
    let left = (screen.left + screen.right - physical(width)) / 2;
    ScreenRect {
        left,
        top: screen.top,
        right: left + physical(width),
        bottom: screen.top + physical(HEIGHT),
    }
}

impl Pill {
    pub(super) fn open(
        display: &Rc<dyn PlatformDisplay>,
        equalizer: bool,
        cx: &mut App,
    ) -> anyhow::Result<WindowHandle<Self>> {
        let rough = gpui::Bounds {
            origin: display.bounds().origin,
            size: gpui::size(px(IDLE_WIDTH), px(HEIGHT)),
        };
        let options = floating_window(rough, Some(display.id()), false);
        cx.open_window(options, |window, cx| {
            let native = NativeSurface::of(window).and_then(|native| {
                native.adopt_as_shell_surface()?;
                let screen = native.display_frame()?;
                native.place(frame(screen, window.scale_factor(), IDLE_WIDTH))?;
                native.reveal(false);
                Ok(native)
            });
            let native = native.map_err(|error| {
                report!("the notch is not where it belongs: {error:#}");
            });
            cx.new(|cx| Self::new(native.ok(), equalizer, cx))
        })
    }

    fn new(native: Option<NativeSurface>, equalizer: bool, cx: &mut Context<Self>) -> Self {
        follow_minutes(cx);
        if let Some(native) = native {
            give_way(native, cx);
        }
        let (player, timer) = (Player::shared(cx), Timer::shared(cx));
        let calls = Calls::shared(cx);
        let this = Self {
            native,
            _changes: [
                cx.observe(&player, |this: &mut Self, _, cx| this.follow(cx)),
                cx.observe(&timer, |this: &mut Self, _, cx| this.follow(cx)),
                cx.observe(&calls, |this: &mut Self, _, cx| this.follow(cx)),
            ],
            player,
            timer,
            calls,
            loudness: equalizer.then(|| cx.new(|_| Loudness::default())),
            width: Spring::new(cx.global::<Theme>().motion.spatial, IDLE_WIDTH),
            placed: IDLE_WIDTH,
        };
        let entity = cx.entity();
        cx.defer(move |cx| entity.update(cx, Self::follow));
        this
    }

    pub(super) fn width(&self) -> f32 {
        self.width.target()
    }

    fn plays(&self, cx: &App) -> bool {
        { self.player.read(cx).now.as_ref() }.is_some_and(|now| now.playing)
    }

    /// Takes over what there is to show, and the width it asks for.
    fn follow(&mut self, cx: &mut Context<Self>) {
        let playing = self.plays(cx);
        let mut width = if playing { MUSIC_WIDTH } else { IDLE_WIDTH };
        if self.timer.read(cx).left().is_some() {
            width += TIMER_WIDTH;
        }
        if !self.calls.read(cx).apps.is_empty() {
            width += CALL_WIDTH;
        }
        self.width.animate_to(width);
        if let Some(loudness) = &self.loudness {
            loudness.update(cx, |loudness, cx| loudness.set_playing(playing, cx));
        }
        cx.notify();
    }

    /// Gives the window the width the pill needs on its way: the larger
    /// one while it moves, and its own once it has settled.
    fn fit(&mut self, window: &Window, cx: &mut Context<Self>) {
        let target = self.width.target();
        let needed = match self.width.is_settled() {
            true => target,
            false => target.max(self.placed),
        };
        let Some(native) = self.native.filter(|_| needed != self.placed) else {
            return;
        };
        self.placed = needed;
        let scale = window.scale_factor();
        // The window must not change while it is drawn.
        cx.defer(move |_| {
            let placed = native
                .display_frame()
                .and_then(|screen| native.place(frame(screen, scale, needed)));
            if let Err(error) = placed {
                report!("the notch is not where it belongs: {error:#}");
            }
        });
    }

    fn open_panel(&self, window: &Window, cx: &mut Context<Self>) {
        let middle = window.viewport_size().width / 2.;
        match PopupAnchor::at(window, middle, cx) {
            Ok(anchor) => cx.defer(move |cx| Popups::toggle(POPUP, anchor, cx)),
            Err(error) => report!("the notch has nowhere to open: {error:#}"),
        }
    }

    /// The picture and the title of what plays.
    fn music(&self, theme: &Theme, cx: &App) -> Option<[AnyElement; 2]> {
        let player = self.player.read(cx);
        let now = player.now.as_ref().filter(|now| now.playing)?;
        let side = px(20.);
        let picture = match player.cover.clone() {
            Some(cover) => img(cover)
                .size(side)
                .flex_none()
                .rounded(px(5.))
                .object_fit(ObjectFit::Cover)
                .into_any_element(),
            None => icon(theme, ICON_NOTE).into_any_element(),
        };
        let title = match now.title.is_empty() {
            true => Language::of(cx).say("Unnamed").to_owned(),
            false => now.title.clone(),
        };
        let title = div().flex_1().min_w_0().child(one_line(title));
        Some([picture, title.into_any_element()])
    }
}

impl Render for Pill {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Notch::theme(cx);
        let colors = theme.colors;
        let width = self.width.value(window);
        self.fit(window, cx);
        let music = self.music(&theme, cx);
        let bars = music.is_some().then(|| self.loudness.clone()).flatten();
        let time = music.is_none().then(|| {
            let now = Language::of(cx).moment(Local::now().naive_local(), "%H:%M");
            div().flex_1().text_center().child(now)
        });
        let timer = self.timer.read(cx).left().map(|(left, _)| {
            let time = div().flex_none().text_color(colors.primary);
            time.child(written(left))
        });
        let call = (!self.calls.read(cx).apps.is_empty())
            .then(|| icon(&theme, ICON_MICROPHONE).text_color(colors.error));
        let pill = div()
            .id("notch")
            .w(px(width.min(self.placed)))
            .h_full()
            .px(px(12.))
            .flex()
            .items_center()
            .gap(theme.spacing.small)
            .overflow_hidden()
            .rounded_b(px(HEIGHT / 2.))
            .bg(colors.surface_container)
            .hover(move |style| style.bg(colors.surface_container_high))
            .font_family(theme.typography.family)
            .font_weight(STRONG)
            .text_size(theme.typography.label_medium())
            .text_color(colors.on_surface)
            .cursor_pointer()
            .on_click(cx.listener(|this, _, window, cx| this.open_panel(window, cx)))
            .children(call)
            .children(music.into_iter().flatten())
            .children(time)
            .children(timer)
            .children(bars);
        let child = div().size_full().flex().justify_center().child(pill);
        ThemeScope {
            theme,
            child: child.into_any_element(),
        }
    }
}
