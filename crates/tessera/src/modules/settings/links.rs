// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Whether `tessera://` links are handed to this Tessera: a switch of the
//! General part. It is kept in the user's registry, not in the file, so
//! it is learned and changed away from the thread that draws.

use gpui::{
    AnyElement, AsyncApp, Context, IntoElement, ParentElement, SharedString, Styled, WeakEntity,
    Window, div,
};

use super::{Control, Settings, card, line, note};
use crate::i18n::Language;
use crate::platform::UriScheme;
use crate::theme::Theme;
use crate::ui::DISABLED_OPACITY;

/// Whether links are handed to this Tessera, once that is known, whether
/// it is being changed, and why the last change failed.
#[derive(Default)]
pub(super) struct Links {
    registered: Option<bool>,
    changing: bool,
    failure: Option<SharedString>,
}

impl Settings {
    /// Learns whether links are handed to this Tessera.
    pub(super) fn ask_about_links(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let registered = cx
                .background_executor()
                .spawn(async { UriScheme::registered() })
                .await;
            this.update(cx, |this, cx| {
                this.links.registered = Some(registered);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Hands links to this Tessera, or takes them back. A press while that
    /// is under way does nothing.
    pub(super) fn toggle_links(&mut self, cx: &mut Context<Self>) {
        let Some(registered) = self.links.registered.filter(|_| !self.links.changing) else {
            return;
        };
        self.links.changing = true;
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let done = cx
                .background_executor()
                .spawn(async move {
                    match registered {
                        true => UriScheme::unregister(),
                        false => UriScheme::register(),
                    }
                })
                .await;
            this.update(cx, |this, cx| {
                this.links.changing = false;
                match done {
                    Ok(()) => {
                        this.links.registered = Some(!registered);
                        this.links.failure = None;
                    }
                    Err(error) => this.links.failure = Some(format!("{error:#}").into()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// The card of the switch: a title and a line, and why the last change
    /// failed. The switch is dimmed until it is known where it stands, and
    /// while it is being changed.
    pub(super) fn links_card(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let on = self.links.registered.unwrap_or(false);
        let theme = *cx.global::<Theme>();
        let language = Language::of(cx);
        let opacity = if self.links.changing || self.links.registered.is_none() {
            DISABLED_OPACITY
        } else {
            1.
        };
        let switch = div()
            .opacity(opacity)
            .child(self.switch_of(Control::Links, on, window, cx));
        let open = line(&theme, language.say("Open in Tessera"), switch);
        let failure = { self.links.failure.clone() }
            .map(|failure| note(&theme, failure).text_color(theme.colors.error));
        card(&theme, language.say("tessera:// links"))
            .child(open)
            .children(failure)
            .into_any_element()
    }
}
