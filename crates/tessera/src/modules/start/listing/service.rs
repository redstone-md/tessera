// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Tells the programs that serve the upkeep of Windows or of another
//! program from those people use, by where they lie and how they are
//! called, which is cheap: no shortcut is opened for it.

use crate::platform::{Shortcut, app_id_in};

/// The folders of the Start menu whose programs are for the upkeep of
/// Windows. They bear these names on the disk in every language.
const SERVICE_FOLDERS: [&str; 11] = [
    "accessibility",
    "accessories",
    "administrative tools",
    "maintenance",
    "startup",
    "system tools",
    "windows accessories",
    "windows ease of access",
    "windows powershell",
    "windows system",
    "windows tools",
];

/// What is used every day although it lies in one of those folders.
const EVERYDAY: [&str; 6] = [
    "notepad",
    "paint",
    "remote desktop connection",
    "snipping tool",
    "windows media player",
    "wordpad",
];

/// The shortcuts of Windows that lie in no folder.
const SERVICE_NAMES: [&str; 7] = [
    "administrative tools",
    "control panel",
    "desktop",
    "immersive control panel",
    "run",
    "task manager",
    "windows tools",
];

/// What ends the family of a package that is a part of Windows itself,
/// and the one of them people open: the Settings app.
const WINDOWS_PUBLISHER: &str = "_cw5n1h2txyewy";
const SETTINGS_APP: &str = "windows.immersivecontrolpanel";

/// The packages of the Store that come with Windows to help with it.
const SERVICE_PACKAGES: [&str; 9] = [
    "microsoft.gethelp",
    "microsoft.getstarted",
    "microsoft.mixedreality.portal",
    "microsoft.oneconnect",
    "microsoft.sechealthui",
    "microsoft.wallet",
    "microsoft.windowsfeedbackhub",
    "microsoftcorporationii.microsoftfamily",
    "microsoftcorporationii.quickassist",
];

/// The words the name of an uninstaller begins with, and, where the
/// whole name or its end is meant, those of what is read and not run.
const UNINSTALLERS: [&str; 9] = [
    "uninstall",
    "uninstaller",
    "deinstallieren",
    "désinstaller",
    "desinstalar",
    "удалить",
    "удаление",
    "деинсталлировать",
    "видалити",
];
const READ_NOT_RUN: [&str; 16] = [
    "changelog",
    "documentation",
    "faq",
    "help",
    "license",
    "manual",
    "manuals",
    "readme",
    "read me",
    "release notes",
    "user guide",
    "website",
    "документация",
    "лицензия",
    "руководство",
    "справка",
];

/// The folders below `Start Menu\Programs` the shortcut at `path` lies
/// in, the outermost first; none where it lies in no such place.
pub fn menu_folders(path: &str) -> Vec<&str> {
    // Either kind of slash parts a path, as Windows takes both.
    let parts: Vec<&str> = { path.split(['\\', '/']) }
        .filter(|part| !part.is_empty())
        .collect();
    let programs = { parts.windows(2) }.position(|pair| {
        pair[0].eq_ignore_ascii_case("Start Menu") && pair[1].eq_ignore_ascii_case("Programs")
    });
    match programs.map(|at| &parts[at + 2..]) {
        Some([folders @ .., _]) => folders.to_vec(),
        _ => Vec::new(),
    }
}

/// Whether `shortcut` is for the upkeep of Windows or of a program rather
/// than a program to use.
pub fn is_service(shortcut: &Shortcut) -> bool {
    if shortcut.is_files() {
        return false;
    }
    let name = shortcut.name.to_lowercase();
    if is_beside_a_program(&name) {
        return true;
    }
    if let Some(id) = app_id_in(&shortcut.path) {
        let family = id.split('!').next().unwrap_or_default().to_lowercase();
        let package = family.split('_').next().unwrap_or_default();
        return package != SETTINGS_APP
            && (family.ends_with(WINDOWS_PUBLISHER) || SERVICE_PACKAGES.contains(&package));
    }
    let path = shortcut.path.to_string_lossy();
    let folders = menu_folders(&path);
    let kept = EVERYDAY.iter().any(|known| name.starts_with(known));
    match folders.is_empty() {
        true => SERVICE_NAMES.contains(&name.as_str()),
        false => {
            !kept && { folders.iter() }
                .any(|folder| SERVICE_FOLDERS.contains(&folder.to_lowercase().as_str()))
        }
    }
}

/// Whether `name`, in small letters, is that of an uninstaller or of
/// something to read that an installer put beside its program.
fn is_beside_a_program(name: &str) -> bool {
    let begins = |word: &&str| {
        name.strip_prefix(*word)
            .is_some_and(|rest| !rest.starts_with(char::is_alphanumeric))
    };
    let ends = |word: &&str| {
        name.strip_suffix(*word)
            .is_some_and(|rest| !rest.ends_with(char::is_alphanumeric))
    };
    { UNINSTALLERS.iter() }.any(|word| begins(word) || ends(word)) || READ_NOT_RUN.iter().any(ends)
}
