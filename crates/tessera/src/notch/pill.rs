// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The pill at the top edge, in a window of its own.

mod bubble;
mod pointer;
mod talk;
mod view;

use std::rc::Rc;
use std::time::Duration;

use gpui::{
    App, AppContext, AsyncApp, Context, Entity, PlatformDisplay, Subscription, Task, WeakEntity,
    Window, WindowHandle, px,
};

use super::config::NotchConfig;
use super::eyes::Eyes;
use super::form::{Form, Morph};
use super::gestures::Turning;
use super::loudness::Loudness;
use super::news::News;
use super::readings::Readings;
use super::{HEIGHT, IDLE_WIDTH, POPUP};
use crate::assistant::Assistant;
use crate::modules::call::Calls;
use crate::modules::clock::follow_minutes;
use crate::modules::media::Player;
use crate::modules::timer::Timer;
use crate::motion::Spring;
use crate::platform::{NativeSurface, ScreenRect};
use crate::popup::{PopupAnchor, Popups, floating_window};
use crate::surface::give_way_over_bars;
use crate::theme::Theme;

/// What tells one piece from another.
type Track = (String, String);

pub(super) struct Pill {
    native: Option<NativeSurface>,
    config: NotchConfig,
    player: Entity<Player>,
    timer: Entity<Timer>,
    calls: Entity<Calls>,
    loudness: Option<Entity<Loudness>>,
    assistant: Entity<Assistant>,
    /// The bars of the microphone while the assistant listens.
    voice: Entity<Loudness>,
    /// Whether the assistant does something, which the pill shows.
    talking: bool,
    left: Readings,
    right: Readings,
    form: Form,
    morph: Morph,
    /// The piece that played last, and whether it does now.
    track: Option<Track>,
    /// The revision of what plays that is shown.
    followed: u64,
    playing: bool,
    hovered: bool,
    /// The form changes once this is over.
    turning_form: Option<Task<()>>,
    /// Counts to a held button, or to a second click.
    pressing: Option<Task<()>>,
    /// Whether the press was held, so that its end is no click.
    was_held: bool,
    wheel: Turning,
    /// How far the circle beside the pill is out, and the room the window
    /// has for it.
    bubble: Spring,
    bubble_placed: f32,
    eyes: Option<Entity<Eyes>>,
    _changes: [Subscription; 4],
}

/// The frame of a window of `size` logical pixels at the middle of the
/// top of `screen`.
fn frame(screen: ScreenRect, scale: f32, (width, height): (f32, f32)) -> ScreenRect {
    let physical = |length: f32| (length * scale).round() as i32;
    let left = (screen.left + screen.right - physical(width)) / 2;
    ScreenRect {
        left,
        top: screen.top,
        right: left + physical(width),
        bottom: screen.top + physical(height),
    }
}

impl Pill {
    pub(super) fn open(
        display: &Rc<dyn PlatformDisplay>,
        config: NotchConfig,
        cx: &mut App,
    ) -> anyhow::Result<WindowHandle<Self>> {
        let size = (IDLE_WIDTH, HEIGHT + config.gap());
        let rough = gpui::Bounds {
            origin: display.bounds().origin,
            size: gpui::size(px(size.0), px(size.1)),
        };
        let options = floating_window(rough, Some(display.id()), false);
        cx.open_window(options, |window, cx| {
            let native = NativeSurface::of(window).and_then(|native| {
                native.adopt_as_shell_surface()?;
                let screen = native.display_frame()?;
                native.place(frame(screen, window.scale_factor(), size))?;
                native.reveal(false);
                Ok(native)
            });
            let native = native.map_err(|error| {
                report!("the notch is not where it belongs: {error:#}");
            });
            cx.new(|cx| Self::new(native.ok(), config, cx))
        })
    }

    fn new(native: Option<NativeSurface>, config: NotchConfig, cx: &mut Context<Self>) -> Self {
        follow_minutes(cx);
        if let Some(native) = native {
            give_way_over_bars(native, cx);
        }
        let (player, timer) = (Player::shared(cx), Timer::shared(cx));
        let (calls, assistant) = (Calls::shared(cx), Assistant::shared(cx));
        let motion = cx.global::<Theme>().motion;
        let mut this = Self {
            native,
            _changes: [
                cx.observe(&player, |this: &mut Self, _, cx| this.follow(cx)),
                cx.observe(&timer, |_, _, cx| cx.notify()),
                cx.observe(&calls, |_, _, cx| cx.notify()),
                cx.observe(&assistant, |this, _, cx| this.follow_assistant(cx)),
            ],
            player,
            timer,
            calls,
            loudness: None,
            assistant,
            voice: cx.new(|_| Loudness::of_voice()),
            talking: false,
            left: Readings::default(),
            right: Readings::default(),
            form: Form::Small,
            morph: Morph::new(&motion, (IDLE_WIDTH, HEIGHT), config.gap()),
            config: NotchConfig::default(),
            track: None,
            followed: 0,
            playing: false,
            hovered: false,
            turning_form: None,
            pressing: None,
            was_held: false,
            wheel: Turning::default(),
            bubble: Spring::new(motion.spatial, 0.),
            bubble_placed: 0.,
            eyes: None,
        };
        this.configure(config, cx);
        this
    }

    /// Takes over what the configuration says; the pill goes over into its
    /// new shape.
    pub(super) fn configure(&mut self, config: NotchConfig, cx: &mut Context<Self>) {
        self.left = Readings::new(&config.left, cx);
        self.right = Readings::new(&config.right, cx);
        self.loudness = match (config.equalizer, self.loudness.take()) {
            (true, None) => Some(Loudness::shared(cx)),
            (true, loudness) => loudness,
            (false, _) => None,
        };
        let color = config.eyes_color();
        self.eyes = { config.eyes }.then(|| cx.new(|cx| Eyes::new(color, self.native, cx)));
        self.config = config;
        if matches!(self.form, Form::Card(_)) {
            self.turn(Form::Small, cx);
        }
        // What plays is no news to a pill that was just made.
        (self.track, self.playing) = self.now(cx);
        self.listen(cx);
        cx.notify();
    }

    pub(super) fn width(&self) -> f32 {
        self.morph.width()
    }

    /// Whether the pill is over the other windows, where it is seen.
    pub(super) fn is_seen(&self) -> bool {
        self.native
            .is_some_and(|native| !native.display_is_filled())
    }

    /// What plays, and whether it does rather than being paused.
    fn now(&self, cx: &App) -> (Option<Track>, bool) {
        let now = self.player.read(cx).now.as_ref();
        let track = now.map(|now| (now.title.clone(), now.artist.clone()));
        (track, now.is_some_and(|now| now.playing))
    }

    /// Has the bars move while something plays.
    fn listen(&self, cx: &mut Context<Self>) {
        if let Some(loudness) = &self.loudness {
            let playing = self.playing;
            loudness.update(cx, |loudness, cx| loudness.set_playing(playing, cx));
        }
    }

    /// Takes over what plays. The position, which goes on every second, is
    /// shown by the card alone and does not have the pill drawn.
    fn follow(&mut self, cx: &mut Context<Self>) {
        let revision = self.player.read(cx).revision;
        if std::mem::replace(&mut self.followed, revision) == revision {
            return;
        }
        let (track, playing) = self.now(cx);
        let another = track.is_some() && track != self.track;
        if another && playing && self.track.is_some() && self.config.announce {
            self.tell(News::Track, cx);
        }
        (self.track, self.playing) = (track.or(self.track.take()), playing);
        self.listen(cx);
        cx.notify();
    }

    /// Changes the form of the pill.
    fn turn(&mut self, form: Form, cx: &mut Context<Self>) {
        self.morph.change(&self.form, &form);
        self.form = form;
        cx.notify();
    }

    /// Changes the form after `wait`, unless another change comes first.
    fn turn_after(
        &mut self,
        wait: Duration,
        cx: &mut Context<Self>,
        turn: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
    ) {
        self.turning_form = Some(cx.spawn(
            async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                cx.background_executor().timer(wait).await;
                this.update(cx, turn).ok();
            },
        ));
    }

    /// Shows `news` for a moment; not while the card is open, and the
    /// answer is whether it does.
    pub(super) fn tell(&mut self, news: News, cx: &mut Context<Self>) -> bool {
        if self.talking || matches!(self.form, Form::Card(_)) {
            return false;
        }
        let stay = news.stay();
        self.turn(Form::News(news), cx);
        self.turn_after(stay, cx, |this, cx| this.turn(Form::Small, cx));
        true
    }

    /// Opens the panel under the pill, which goes back to being small.
    pub(super) fn open_panel(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.turning_form = None;
        if !matches!(self.form, Form::Small) {
            self.turn(Form::Small, cx);
        }
        let middle = window.viewport_size().width / 2.;
        match PopupAnchor::at(window, middle, cx) {
            Ok(anchor) => cx.defer(move |cx| Popups::toggle(POPUP, anchor, cx)),
            Err(error) => report!("the notch has nowhere to open: {error:#}"),
        }
    }

    /// Gives the window the room the pill needs on its way, and its own
    /// once it has settled.
    fn fit(&mut self, window: &Window, cx: &mut Context<Self>) {
        let beside = self.bubble_room();
        let same = std::mem::replace(&mut self.bubble_placed, beside) == beside;
        let (Some(native), false) = (self.native, self.morph.fit().is_none() && same) else {
            return;
        };
        let (width, height) = self.morph.placed();
        let room = (width + beside, height);
        let scale = window.scale_factor();
        // The window must not change while it is drawn.
        cx.defer(move |_| {
            let placed = native
                .display_frame()
                .and_then(|screen| native.place(frame(screen, scale, room)));
            if let Err(error) = placed {
                report!("the notch is not where it belongs: {error:#}");
            }
        });
    }
}
