// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What Windows hands to this Tessera: `tessera://` links, the folders
//! other programs open, and the start of the session. All are kept in the user's registry, not in the
//! file, so they are learned and changed away from the thread that draws.

use std::collections::HashMap;

use gpui::{
    AnyElement, AsyncApp, Context, IntoElement, ParentElement, SharedString, Styled, WeakEntity,
    Window, div,
};

use super::{Control, Settings, card, line, note};
use crate::i18n::Language;
use crate::platform::{FolderHandler, Installation, UriScheme};
use crate::theme::Theme;
use crate::ui::DISABLED_OPACITY;

/// Something Windows can hand to Tessera.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Handled {
    Links,
    Folders,
    /// The start of the session.
    SignIn,
}

impl Handled {
    pub(super) const ALL: [Self; 3] = [Self::Links, Self::Folders, Self::SignIn];

    /// Whether it is handed to this Tessera.
    fn read(self) -> bool {
        match self {
            Self::Links => UriScheme::registered(),
            Self::SignIn => Installation::starts_with_session(),
            Self::Folders => {
                let program = std::env::current_exe().ok();
                let name = program.as_deref().and_then(|program| program.file_name());
                let name = name.map(|name| name.to_string_lossy().into_owned());
                name.is_some_and(|name| FolderHandler::read().is_tessera(&name))
            }
        }
    }

    /// Hands it to this Tessera, or gives it back.
    fn hand(self, over: bool) -> anyhow::Result<()> {
        match (self, over) {
            (Self::Links, true) => UriScheme::register(),
            (Self::Links, false) => UriScheme::unregister(),
            (Self::SignIn, on) => Installation::start_with_session(on),
            (Self::Folders, true) => FolderHandler::install().map(drop),
            (Self::Folders, false) => FolderHandler::revert().map(drop),
        }
    }
}

/// Whether something is handed to this Tessera, once that is known,
/// whether it is being changed, and why the last change failed.
#[derive(Default)]
struct Standing {
    handed: Option<bool>,
    changing: bool,
    failure: Option<SharedString>,
}

/// How everything Windows can hand over stands.
#[derive(Default)]
pub(super) struct Handlers(HashMap<Handled, Standing>);

impl Settings {
    /// Learns whether `what` is handed to this Tessera.
    pub(super) fn ask_about(&mut self, what: Handled, cx: &mut Context<Self>) {
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let handed = cx.background_executor().spawn(async move { what.read() });
            let handed = handed.await;
            this.update(cx, |this, cx| {
                this.handlers.0.entry(what).or_default().handed = Some(handed);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Hands `what` to this Tessera, or gives it back. A press while that
    /// is under way does nothing.
    pub(super) fn toggle_handled(&mut self, what: Handled, cx: &mut Context<Self>) {
        let standing = self.handlers.0.entry(what).or_default();
        let Some(handed) = standing.handed.filter(|_| !standing.changing) else {
            return;
        };
        standing.changing = true;
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let done = cx
                .background_executor()
                .spawn(async move { what.hand(!handed) });
            let done = done.await;
            this.update(cx, |this, cx| {
                let standing = this.handlers.0.entry(what).or_default();
                standing.changing = false;
                match done {
                    Ok(()) => {
                        standing.handed = Some(!handed);
                        standing.failure = None;
                    }
                    Err(error) => standing.failure = Some(format!("{error:#}").into()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// The line of `what`, called `title`, with its switch, and under it
    /// why the last change failed. The switch is dimmed until it is known
    /// where it stands, and while it is being changed.
    pub(super) fn handled_line(
        &mut self,
        what: Handled,
        title: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.global::<Theme>();
        let standing = self.handlers.0.entry(what).or_default();
        let on = standing.handed.unwrap_or(false);
        let settled = standing.handed.is_some() && !standing.changing;
        let failure = { standing.failure.clone() }
            .map(|failure| note(&theme, failure).text_color(theme.colors.error));
        let switch = div()
            .opacity(if settled { 1. } else { DISABLED_OPACITY })
            .child(self.switch_of(Control::Handle(what), on, window, cx));
        div()
            .flex()
            .flex_col()
            .gap(theme.spacing.tiny)
            .child(line(&theme, Language::of(cx).say(title), switch))
            .children(failure)
            .into_any_element()
    }

    /// The card of the links.
    pub(super) fn links_card(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let open = self.handled_line(Handled::Links, "Open in Tessera", window, cx);
        let theme = *cx.global::<Theme>();
        card(&theme, Language::of(cx).say("tessera:// links"))
            .child(open)
            .into_any_element()
    }
}
