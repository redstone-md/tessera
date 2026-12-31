// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! How this Tessera stands in the user's Windows: whether it starts with
//! the session, whether another one runs, and the version the list of
//! installed applications gives for it. `packaging/tessera.iss` writes the
//! same names.

#![allow(unsafe_code)]

use std::path::Path;
use std::sync::OnceLock;

use anyhow::{Result, anyhow};
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_SAM_FLAGS};
use windows::Win32::System::Threading::CreateMutexW;
use windows::core::w;

use super::registry::Key;
use super::startup::{RUN, StartupEntry, TESSERA};

/// What the installer writes about the Tessera it installed.
const INSTALLED: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Tessera_is1";

/// Tessera as an installed program.
pub struct Installation;

impl Installation {
    /// Whether this program starts with the session.
    pub fn starts_with_session() -> bool {
        let Some(command) = sign_in_command() else {
            return false;
        };
        let written = Key::read(HKEY_CURRENT_USER, RUN, REG_SAM_FLAGS(0));
        let written = written.and_then(|key| key.text(TESSERA));
        written.is_some_and(|written| written.eq_ignore_ascii_case(&command))
            // Task Manager may have switched it off.
            && StartupEntry::of_tessera().is_some_and(|entry| entry.enabled)
    }

    /// Has this program start with the session, or no longer.
    pub fn start_with_session(on: bool) -> Result<()> {
        let failed = "whether Tessera starts with Windows was not written";
        let (key, _) = Key::create(HKEY_CURRENT_USER, RUN, REG_SAM_FLAGS(0), false)
            .map_err(|failure| failure.into_error(failed))?;
        let written = match sign_in_command().filter(|_| on) {
            Some(command) => key.set_text(TESSERA, &command),
            None => key.delete(TESSERA),
        };
        written.map_err(|failure| failure.into_error(failed))?;
        match StartupEntry::of_tessera().filter(|entry| on && !entry.enabled) {
            Some(entry) => {
                { entry.set_enabled(true) }.map_err(|refusal| anyhow!("{failed}: {refusal:?}"))
            }
            None => Ok(()),
        }
    }

    /// Claims to be the one Tessera of the session; `false` where another
    /// runs. It is held until the program ends.
    pub fn claim_session() -> bool {
        static CLAIM: OnceLock<bool> = OnceLock::new();
        *CLAIM.get_or_init(|| {
            // SAFETY: the name is a literal; the handle is left open on
            // purpose, so that the name lives as long as the program.
            unsafe {
                let made = CreateMutexW(None, false, w!("Tessera.Session"));
                made.is_err() || GetLastError() != ERROR_ALREADY_EXISTS
            }
        })
    }

    /// Has the list of installed applications say `version`, where the
    /// installer put this program there: an update replaces the program
    /// without it.
    pub fn tell_version(version: &str) {
        let Ok(Some(key)) = Key::open(HKEY_CURRENT_USER, INSTALLED, KEY_READ | KEY_SET_VALUE)
        else {
            return;
        };
        let program = std::env::current_exe().ok();
        let own = program.as_deref().and_then(Path::parent);
        let there = key.text("InstallLocation").is_some_and(|there| {
            own.is_some_and(|own| {
                let own = own.to_string_lossy();
                there.trim_end_matches('\\').eq_ignore_ascii_case(&own)
            })
        });
        if there
            && key.text("DisplayVersion").as_deref() != Some(version)
            && let Err(failure) = key.set_text("DisplayVersion", version)
        {
            let error = failure.into_error("the list of applications keeps the earlier version");
            report!("{error:#}");
        }
    }
}

/// The command that starts this program with the session.
fn sign_in_command() -> Option<String> {
    let program = std::env::current_exe().ok()?;
    Some(format!("\"{}\"", program.display()))
}
