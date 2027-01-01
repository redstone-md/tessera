// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The dialog of Windows that chooses files and folders, asked for by a
//! popup, which gives way to it.

use std::path::PathBuf;
use std::time::Duration;

use gpui::{App, AsyncApp, PathPromptOptions, SharedString};

use super::Popups;

/// How long the popup has to close before the dialog opens: it closes when
/// another window is in front, and would take the dialog with it.
const AFTER: Duration = Duration::from_millis(350);

impl Popups {
    /// Closes the open popup and has the user choose a file, or a folder
    /// with `folder`, in a dialog whose button says `prompt`; `done` gets
    /// what was chosen, or `None` where the dialog was left.
    pub fn choose_path(
        folder: bool,
        prompt: SharedString,
        cx: &mut App,
        done: impl FnOnce(Option<PathBuf>, &mut App) + 'static,
    ) {
        cx.defer(Self::close);
        cx.spawn(async move |cx: &mut AsyncApp| {
            cx.background_executor().timer(AFTER).await;
            let options = PathPromptOptions {
                files: !folder,
                directories: folder,
                multiple: false,
                prompt: Some(prompt),
            };
            let Ok(chosen) = cx.update(|cx| cx.prompt_for_paths(options)) else {
                return;
            };
            let path = match chosen.await {
                Ok(Ok(Some(paths))) => paths.into_iter().next(),
                Ok(Err(error)) => {
                    report!("no path can be chosen: {error:#}");
                    None
                }
                _ => None,
            };
            cx.update(|cx| done(path, cx)).ok();
        })
        .detach();
    }
}
