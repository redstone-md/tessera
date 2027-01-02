// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Tessera desktop shell entry point.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[macro_use]
mod report;

mod actions;
mod assistant;
mod autoplay;
mod badges;
mod banners;
mod bar_menu;
mod bar_options;
mod calendar_events;
mod cat;
mod clipboard;
mod config;
mod corners;
mod desk;
mod desktop;
mod explorer_args;
mod extension;
mod field;
mod file_index;
mod files;
mod flyout;
mod games;
mod glass;
mod i18n;
mod icon_packs;
mod icons;
mod jump_menu;
mod keys;
mod looks;
mod menu;
mod module;
mod modules;
mod motion;
mod notch;
mod notices;
mod notifications_store;
mod options;
mod panel;
mod peek;
mod performance;
mod pictures;
mod platform;
mod popup;
mod power_warnings;
mod preview;
mod releases;
mod rules;
mod runners;
mod session;
mod shell;
mod shell_entries;
mod snap;
mod startup;
mod surface;
mod switcher;
mod taskview;
mod theme;
mod theme_scope;
mod tiling;
mod time_zones;
mod tip;
mod tray_settings;
mod ui;
mod veil;
mod waiting;
mod wallpaper;
mod window_actions;
mod window_menu;
mod workspaces;

use std::time::Duration;

use gpui::{App, Application, AsyncApp};

use crate::config::Config;
use crate::platform::Taskbar;
use crate::shell::Shell;

/// How often the taskbar is checked for having been shown again.
const TASKBAR_CHECK_INTERVAL: Duration = Duration::from_secs(1);

fn main() {
    if Taskbar::run_watchdog_if_requested(std::env::args().skip(1))
        || platform::read_desktop_if_requested(std::env::args().skip(1))
        || session::hand_over_if_requested(std::env::args().skip(1))
    {
        return;
    }
    if let Some(code) = session::run_command_if_requested(std::env::args().skip(1)) {
        std::process::exit(code);
    }
    if let Some(handed) = keys::send_if_requested(std::env::args().skip(1)) {
        std::process::exit(if handed { 0 } else { 1 });
    }
    session::detect(std::env::args().skip(1));
    // As the shell, the start is written down before anything else, and
    // the session may go to Explorer instead.
    if !session::guard(std::env::args().skip(1)) {
        return;
    }
    let successor = Taskbar::wait_for_predecessor(std::env::args().skip(1));
    // A second one would lay its bars over those of the first. The one
    // that takes over does not ask, as the first may be slow to go, and a
    // build being worked on runs beside the installed one.
    let alone = platform::Installation::claim_session();
    if !alone && !successor && !cfg!(debug_assertions) {
        report!("Tessera runs already");
        return;
    }
    // Decided before anything is opened; as the shell of the session
    // Tessera finds no taskbar of Explorer to hide.
    let shell = platform::shell_mode();
    config::scenes::renew_themes();
    let mut config = Config::load();
    session::adjust(&mut config);
    // As the shell, the desktop window is made (waiting at most two
    // seconds) before the wallpaper looks for it.
    session::start_host(&config.shell);
    Application::new().run(move |cx: &mut App| {
        match (!shell).then(Taskbar::hide_until_exit) {
            None => {}
            Some(Ok(())) => cx
                .spawn(async move |cx: &mut AsyncApp| {
                    loop {
                        cx.background_executor().timer(TASKBAR_CHECK_INTERVAL).await;
                        Taskbar::keep_hidden();
                    }
                })
                .detach(),
            Some(Err(error)) => report!("the Windows taskbar stays visible: {error:#}"),
        }
        // Before the surfaces open, so that a start that fails also
        // leaves the session to Explorer.
        session::app_started(&config.shell, cx);
        if let Err(error) = Shell::start(config, cx) {
            report!("the shell does not start: {error:#}");
            cx.quit();
        }
    });
}
