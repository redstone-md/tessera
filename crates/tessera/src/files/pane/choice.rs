// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The bar over the foot of a pane while items are chosen in it: how many
//! they are, and what is done with files most.

use std::time::Duration;

use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels,
    SharedString, StatefulInteractiveElement, Styled, Task, TextRun, Window, div, font,
    prelude::FluentBuilder, px,
};

use super::super::view::tool_button;
use super::{FolderPane, ICON_BIN, ICON_CLOSE, ICON_COPY, ICON_CUT, ICON_RENAME};
use crate::i18n::Language;
use crate::motion::Spring;
use crate::platform::double_click_time;
use crate::theme::Theme;
use crate::ui::{InstantStates, icon, one_line, tooltip};

/// Measures of the bar, in logical pixels: how high it is, how far it
/// keeps from the foot of the pane, and how far below its place it starts.
const HEIGHT: f32 = 52.;
const LIFT: f32 = 16.;
const RISE: f32 = 12.;

/// The room a list leaves below its last row for the bar.
pub(super) const ROOM: f32 = HEIGHT + LIFT * 2.;

/// What the bar holds before how many items are chosen.
const START: Pixels = px(20.);

/// The side of a button without its name.
const BUTTON: Pixels = px(36.);

/// How much the bar says, by the room there is for it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Form {
    /// The size of what is chosen, and buttons with glyphs and names.
    Full,
    /// Buttons with their names alone.
    Named,
    /// Buttons with their glyphs alone.
    Glyphs,
    /// Those buttons and nothing else, as narrow as they must be.
    Least,
}

impl Form {
    /// The form that fits in `room` with `count`, `bytes` and the names of
    /// the buttons as wide as they are drawn.
    fn fitting(
        room: Pixels,
        theme: &Theme,
        count: Pixels,
        bytes: Pixels,
        names: &[Pixels],
    ) -> Self {
        let (small, medium) = (theme.spacing.small, theme.spacing.medium);
        let ends = START + count + small + BUTTON + small;
        let named = |inside: Pixels| { names.iter() }.fold(ends, |sum, name| sum + *name + inside);
        let glyph = theme.typography.icon_size + small;
        if named(medium * 2. + glyph) + bytes + small <= room {
            Self::Full
        } else if named(small * 2.) <= room {
            Self::Named
        } else if ends + BUTTON * DEEDS.len() as f32 <= room {
            Self::Glyphs
        } else {
            Self::Least
        }
    }
}

/// How long after the last moment for the second click of a double click
/// the bar comes, as that click would otherwise land on the bar where it
/// comes up under the pointer.
const MARGIN: Duration = Duration::from_millis(50);

/// Whether the bar is up, and how far it has come.
pub(super) struct ChoiceBar {
    up: bool,
    waiting: Option<Task<()>>,
    shown: Spring,
}

impl ChoiceBar {
    pub(super) fn new(cx: &gpui::App) -> Self {
        Self {
            up: false,
            waiting: None,
            shown: Spring::new(cx.global::<Theme>().motion.effects, 0.),
        }
    }

    /// Has a bar that is not up yet wait anew, as after another press.
    pub(super) fn hold(&mut self) {
        if !self.up {
            self.waiting = None;
        }
    }

    fn put_away(&mut self) {
        self.up = false;
        self.waiting = None;
        self.shown.jump_to(0.);
    }
}

/// What a button of the bar does.
type Deed = fn(&mut FolderPane, &mut Window, &mut Context<FolderPane>);

/// The buttons of the bar: the glyph, the name and the deed of each.
const DEEDS: [(&str, &str, Deed); 4] = [
    (ICON_COPY, "Copy", |pane, _, _| pane.put_on_clipboard(false)),
    (ICON_CUT, "Cut", |pane, _, _| pane.put_on_clipboard(true)),
    (ICON_RENAME, "Rename", FolderPane::rename_chosen),
    (ICON_BIN, "Delete", |pane, _, cx| pane.delete(false, cx)),
];

impl FolderPane {
    /// The bar, where items are chosen. The Recycle Bin has one of its
    /// own, and a name being written is not to be covered.
    pub(super) fn render_choice(
        &mut self,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let busy = self.rename.is_some() || self.batch.is_some();
        if self.selection.chosen.is_empty() || busy || self.in_bin() {
            self.choice_bar.put_away();
            return None;
        }
        if !self.choice_bar.up {
            if self.choice_bar.waiting.is_none() {
                let delay = double_click_time() + MARGIN;
                self.choice_bar.waiting = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(delay).await;
                    this.update(cx, |this, cx| {
                        this.choice_bar.up = true;
                        this.choice_bar.shown.animate_to(1.);
                        cx.notify();
                    })
                    .ok();
                }));
            }
            return None;
        }
        let shown = self.choice_bar.shown.value(window);
        let language = Language::of(cx);
        let (count, bytes) = self.choice_text(language);
        let color = theme.colors.on_surface;
        let width_of = |text: &str| {
            let run = TextRun {
                len: text.len(),
                font: font(theme.typography.family),
                color,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let text = SharedString::from(text.to_owned());
            let size = theme.typography.label_size;
            { window.text_system() }
                .shape_line(text, size, &[run], None)
                .width
                .ceil()
        };
        let form = Form::fitting(
            px(self.width.get()) - theme.spacing.small * 2.,
            theme,
            width_of(&count),
            bytes.as_deref().map_or(px(0.), width_of),
            &DEEDS.map(|(_, name, _)| width_of(language.say(name))),
        );
        let bytes = bytes.filter(|_| form == Form::Full);
        let buttons = DEEDS.into_iter().map(|(glyph, said, deed)| {
            let name = language.say(said);
            div()
                .id(name)
                .debug_selector(|| format!("files-choice-{said}"))
                .h(BUTTON)
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .gap(theme.spacing.small)
                .rounded(theme.shape.full)
                .cursor_pointer()
                .instant_states(gpui::transparent_black(), color)
                .map(|button| match form {
                    Form::Full => button
                        .px(theme.spacing.medium)
                        .child(icon(theme, glyph))
                        .child(name),
                    Form::Named => button.px(theme.spacing.small).child(name),
                    Form::Glyphs | Form::Least => button
                        .w(BUTTON)
                        .when(form == Form::Least, |button| button.flex_shrink().min_w_0())
                        .child(icon(theme, glyph))
                        .tooltip(tooltip(name.into())),
                })
                .on_click(cx.listener(move |this, _, window, cx| deed(this, window, cx)))
        });
        let bar = div()
            .id("files-choice")
            .debug_selector(|| "files-choice".to_owned())
            .occlude()
            // The keys go to the pane whose bar is pressed, as they do to
            // one whose list is: what a button does may ask for them.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| this.take_focus(window, cx)),
            )
            .h(px(HEIGHT))
            .min_w_0()
            .flex()
            .items_center()
            .px(theme.spacing.small)
            .rounded(theme.shape.full)
            .bg(theme.colors.surface_container_highest)
            .shadow_lg()
            .text_size(theme.typography.label_size)
            .text_color(color)
            .children((form != Form::Least).then(|| {
                div()
                    .min_w_0()
                    .pl(START - theme.spacing.small)
                    .pr(theme.spacing.small)
                    .child(one_line(count))
            }))
            .children(bytes.map(|bytes| {
                div()
                    .flex_none()
                    .pr(theme.spacing.small)
                    .text_color(theme.colors.on_surface_variant)
                    .child(bytes)
            }))
            .children(buttons)
            .children((form != Form::Least).then(|| {
                tool_button(theme, "files-choice-end", ICON_CLOSE, true)
                    .rounded(theme.shape.full)
                    .tooltip(tooltip(language.say("Clear the selection").into()))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.selection.clear();
                        cx.notify();
                    }))
            }));
        Some(
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom(px(LIFT - RISE * (1. - shown)))
                .px(theme.spacing.small)
                .flex()
                .justify_center()
                .opacity(shown)
                .child(bar)
                .into_any_element(),
        )
    }
}
