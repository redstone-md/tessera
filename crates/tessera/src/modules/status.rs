// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The state of the computer in one button: the connection, the sound and
//! the battery, each as its icon. Widget: `status`, which takes the place
//! of `network`, `volume` and `battery` where one click is to open the
//! quick settings, as on the taskbar of Windows 11 and the bar of GNOME.

use gpui::{
    AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement, Render,
    ScrollWheelEvent, Subscription, Window,
};

use crate::module::{Module, WidgetRegistry};
use crate::modules::network::NetworkState;
use crate::modules::sound::{Sound, VolumeChange, WHEEL_STEP, Wheel};
use crate::modules::system::{Watchable, Watched};
use crate::theme::Theme;
use crate::ui::{icon, pill};

pub struct StatusModule;

impl Module for StatusModule {
    fn name(&self) -> &'static str {
        "status"
    }

    fn register(&self, widgets: &mut WidgetRegistry) -> anyhow::Result<()> {
        widgets.register("status", |_, cx| cx.new(Status::new).into())
    }
}

struct Status {
    network: Entity<NetworkState>,
    sound: Entity<Sound>,
    battery: Watched,
    wheel: Wheel,
    _changes: [Subscription; 3],
}

impl Status {
    fn new(cx: &mut Context<Self>) -> Self {
        let (network, sound) = (NetworkState::shared(cx), Sound::shared(cx));
        let battery = Watched::new(Watchable::Battery, cx);
        let changes = [
            cx.observe(&network, |_, _, cx| cx.notify()),
            cx.observe(&sound, |_, _, cx| cx.notify()),
            battery.follow(cx),
        ];
        Self {
            network,
            sound,
            battery,
            wheel: Wheel::default(),
            _changes: changes,
        }
    }
}

impl Render for Status {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        let battery = self.battery.shown(cx).map(|(glyph, _)| glyph);
        let glyphs = [
            Some(self.network.read(cx).glyph()),
            self.sound.read(cx).glyph(),
            battery,
        ];
        pill(&theme)
            .on_scroll_wheel(cx.listener(|this, event: &ScrollWheelEvent, _, cx| {
                let notches = this.wheel.notches(event);
                if notches != 0 {
                    VolumeChange::By(notches * WHEEL_STEP).apply(cx);
                }
            }))
            .children(
                glyphs
                    .into_iter()
                    .flatten()
                    .map(|glyph| icon(&theme, glyph)),
            )
    }
}
