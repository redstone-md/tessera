// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The card of one task in the planner.

use std::path::PathBuf;
use std::time::Duration;

use gpui::{
    AnyElement, App, AppContext, AsyncApp, Context, InteractiveElement, IntoElement, ObjectFit,
    ParentElement, PathPromptOptions, Render, SharedString, StatefulInteractiveElement, Styled,
    StyledImage, Window, div, img, px,
};

use super::Planner;
use crate::i18n::Language;
use crate::modules::day::file::Task;
use crate::modules::day::parts::open;
use crate::modules::day::store::Day;
use crate::modules::day::tasks::{check, remove};
use crate::popup::Popups;
use crate::theme::Theme;
use crate::ui::round_button;

const ICON_PICTURE: &str = "\u{e8b9}";

/// How long the popup has to close before the dialog opens: it closes when
/// another window is in front, and would take the dialog with it.
const DIALOG_AFTER: Duration = Duration::from_millis(250);

/// The task that is dragged, and what is drawn under the pointer.
pub(super) struct Carried {
    pub(super) index: usize,
    text: SharedString,
}

struct Ghost(SharedString);

impl Render for Ghost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.global::<Theme>();
        div()
            .max_w(px(160.))
            .p(theme.spacing.small)
            .rounded(theme.in_card_radius())
            .bg(theme.colors.surface_container_highest)
            .text_color(theme.colors.on_surface)
            .text_size(theme.typography.label_medium())
            .child(self.0.clone())
    }
}

impl Planner {
    pub(super) fn card(
        &mut self,
        theme: &Theme,
        index: usize,
        task: &Task,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = theme.colors;
        let picture = { task.picture.as_deref() }.and_then(|path| {
            self.pictures
                .picture(path, |this: &mut Self| &mut this.pictures, cx)
        });
        let has_picture = task.picture.is_some();
        let text = div().flex_1().min_w_0().child(task.text.clone());
        let text = match task.done {
            true => text.line_through().text_color(colors.on_surface_variant),
            false => text,
        };
        let carried = Carried {
            index,
            text: task.text.clone().into(),
        };
        let choose = round_button(
            ("task-picture", index),
            theme,
            ICON_PICTURE,
            match has_picture {
                true => colors.primary,
                false => colors.on_surface_variant,
            },
        )
        .on_click(cx.listener(move |_, _, _, cx| match has_picture {
            true => set_picture(index, None, cx),
            false => choose_picture(index, cx),
        }));
        div()
            .id(("task-card", index))
            .flex_none()
            .p(theme.spacing.small)
            .flex()
            .flex_col()
            .gap(theme.spacing.tiny)
            .rounded(theme.in_card_radius())
            .bg(colors.surface_container_highest)
            .cursor_grab()
            .on_drag(carried, |carried, _, _, cx| {
                let text = carried.text.clone();
                cx.new(|_| Ghost(text))
            })
            .children(picture.map(|picture| {
                img(picture)
                    .w_full()
                    .h(px(72.))
                    .rounded(theme.in_card_radius())
                    .object_fit(ObjectFit::Cover)
            }))
            .child(div().text_size(theme.typography.label_medium()).child(text))
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(check(theme, index, task.done))
                    .child(div().flex_1())
                    .child(choose)
                    .child(remove(theme, index)),
            )
            .into_any_element()
    }
}

/// Has the user choose the picture of the task at `index`, and shows the
/// planner again after it.
fn choose_picture(index: usize, cx: &mut Context<Planner>) {
    let prompt = SharedString::new_static(Language::of(cx).say("Open"));
    cx.defer(Popups::close);
    cx.spawn(async move |_, cx: &mut AsyncApp| {
        cx.background_executor().timer(DIALOG_AFTER).await;
        let options = PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(prompt),
        };
        let Ok(chosen) = cx.update(|cx| cx.prompt_for_paths(options)) else {
            return;
        };
        let chosen = match chosen.await {
            Ok(Ok(Some(paths))) => paths.into_iter().next(),
            Ok(Err(error)) => {
                report!("no picture can be chosen: {error:#}");
                None
            }
            _ => None,
        };
        cx.update(|cx| {
            if chosen.is_some() {
                set_picture(index, chosen, cx);
            }
            open("planner", cx);
        })
        .ok();
    })
    .detach();
}

fn set_picture(index: usize, picture: Option<PathBuf>, cx: &mut App) {
    Day::change(cx, |file| {
        if let Some(task) = file.tasks.get_mut(index) {
            task.picture = picture;
        }
    });
}
