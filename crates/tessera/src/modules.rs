// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The modules the shell is assembled from.

mod airplane;
mod app_icons;
mod bluetooth;
mod brightness;
mod calendar;
pub mod call;
mod clipboard;
pub mod clock;
pub mod color_picker;
mod command;
mod connections;
mod control;
pub mod day;
mod decor;
pub mod devices;
mod display_mode;
mod display_settings;
mod focused;
mod folder;
mod games;
mod hdr;
mod hotspot;
mod keyboard;
mod label;
mod launcher;
mod look;
mod looks;
pub mod mac_keys;
mod marketplace;
pub mod media;
mod menu_bar;
mod network;
pub mod night;
mod notifications;
mod open_file;
mod overview;
mod plan;
mod power_dialog;
mod power_mode;
mod power_settings;
pub mod privacy;
mod problems;
mod quick;
mod record;
mod run;
mod runner;
mod session;
mod settings;
mod settings_parts;
pub mod sound;
mod spacer;
pub mod start;
mod startup;
mod status;
pub mod system;
mod tiling;
pub mod timer;
mod trash;
mod tray;
pub mod turbo;
mod update;
mod user;
mod wallpaper;
mod wallpaper_settings;
mod wifi;
pub mod windows;
mod windows_keys;
mod winx;
mod workspaces;

use crate::config::Config;
use crate::extension::ExtensionsModule;
use crate::files::FilesModule;
use crate::module::Module;
use crate::session::ShellModule;
pub use marketplace::Updates;
pub use power_dialog::DesktopClosing;
pub use settings::{Settings, widget_choices};

/// Every module the shell starts with; the last one loads extensions.
pub fn builtin(config: &Config) -> Vec<Box<dyn Module>> {
    vec![
        Box::new(clock::ClockModule),
        Box::new(bluetooth::BluetoothModule),
        Box::new(calendar::CalendarModule),
        Box::new(clipboard::ClipboardModule::of(&config.clipboard)),
        Box::new(command::CommandModule),
        Box::new(menu_bar::MenuBarModule),
        Box::new(connections::ConnectionsModule),
        Box::new(control::ControlModule),
        Box::new(day::DayModule),
        Box::new(decor::DecorModule),
        Box::new(display_mode::DisplayModeModule),
        Box::new(display_settings::DisplaySettingsModule),
        Box::new(devices::DevicesModule),
        Box::new(FilesModule),
        Box::new(focused::FocusedModule),
        Box::new(keyboard::KeyboardModule),
        Box::new(label::LabelModule),
        Box::new(launcher::LauncherModule),
        Box::new(run::RunModule),
        Box::new(runner::RunnerModule),
        Box::new(marketplace::MarketplaceModule {
            registries: config.registries(),
        }),
        Box::new(media::MediaModule),
        Box::new(network::NetworkModule),
        Box::new(notifications::NotificationsModule),
        Box::new(problems::ProblemsModule),
        Box::new(session::SessionModule),
        Box::new(ShellModule),
        Box::new(settings::SettingsModule),
        Box::new(start::StartModule),
        Box::new(startup::StartupModule),
        Box::new(status::StatusModule),
        Box::new(sound::SoundModule),
        Box::new(spacer::SpacerModule),
        Box::new(brightness::BrightnessModule),
        Box::new(system::SystemModule),
        Box::new(tiling::TilingModule),
        Box::new(timer::TimerModule),
        Box::new(call::CallModule),
        Box::new(crate::notch::NotchModule),
        Box::new(crate::assistant::AssistantModule),
        Box::new(look::LookModule),
        Box::new(hdr::HdrModule),
        Box::new(record::RecordModule),
        Box::new(color_picker::ColorPickerModule),
        Box::new(games::GamesModule),
        Box::new(folder::FolderModule),
        Box::new(open_file::OpenFileModule),
        Box::new(turbo::TurboModule),
        Box::new(looks::LooksModule),
        Box::new(plan::PlanModule),
        Box::new(power_dialog::PowerDialogModule),
        Box::new(privacy::PrivacyModule),
        Box::new(trash::TrashModule),
        Box::new(update::UpdateModule),
        Box::new(tray::TrayModule),
        Box::new(user::UserModule),
        Box::new(wallpaper::WallpaperModule),
        Box::new(wallpaper_settings::WallpaperSettingsModule),
        Box::new(wifi::WifiModule),
        Box::new(windows::WindowsModule),
        Box::new(windows_keys::WindowsKeysModule),
        Box::new(mac_keys::MacKeysModule),
        Box::new(winx::WinxModule),
        Box::new(workspaces::WorkspacesModule),
        Box::new(overview::OverviewModule),
        Box::new(crate::snap::SnapModule),
        Box::new(quick::QuickModule),
        Box::new(airplane::AirplaneModule),
        Box::new(hotspot::HotspotModule),
        Box::new(power_mode::PowerModeModule),
        Box::new(power_settings::PowerSettingsModule),
        Box::new(night::NightModule),
        Box::new(crate::peek::PeekModule),
        Box::new(ExtensionsModule {
            settings: config.extensions.clone(),
        }),
    ]
}
