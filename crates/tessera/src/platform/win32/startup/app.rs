// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The programs that start with the session as the settings list them.

use super::super::shortcuts::Shortcut;
use super::super::version_info::FileVersion;
use super::{Origin, StartupEntry, StartupSource};

/// A program that starts with the session as the user is shown it, the
/// way Task Manager shows it: by the name and the icon of what starts,
/// and who made it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartupApp {
    pub entry: StartupEntry,
    /// What starts: a program file, a file of a Startup folder, or the
    /// path that names a packaged application, with the name its file
    /// gives it (`FileDescription`), or else that of the entry.
    pub program: Shortcut,
    /// Who made it, as its file or its package says.
    pub publisher: Option<String>,
}

impl StartupApp {
    /// Every program that starts with the session, but for those of
    /// Active Setup and `RunOnce`, which start once: by name, as Task
    /// Manager lists them, those of one name in the order they start in.
    /// A source that cannot be read is reported and left out.
    pub fn all() -> Vec<Self> {
        let sources = StartupSource::IN_ORDER.into_iter();
        let entries = sources.flat_map(StartupEntry::of);
        // Tessera itself has a switch of its own.
        let others = entries.filter(|entry| !entry.is_tessera());
        let mut apps: Vec<Self> = others.map(Self::of).collect();
        by_name(&mut apps);
        apps
    }

    /// The program `entry` starts, named as its file names it. A file of
    /// a Startup folder that is a shortcut keeps the name of the
    /// shortcut, as it has no description of its own.
    fn of(entry: StartupEntry) -> Self {
        let path = entry.program();
        let (description, publisher) = match &entry.origin {
            Origin::Task(task) => (None, task.publisher.clone()),
            Origin::Value(_) | Origin::File(_) => {
                let version = FileVersion::of(&path);
                (version.description, version.company)
            }
        };
        let name = description.unwrap_or_else(|| entry.name.clone());
        Self {
            entry,
            program: Shortcut { name, path },
            publisher,
        }
    }
}

/// Puts `apps` in the order of their names, whatever their case; those
/// of one name keep their order.
fn by_name(apps: &mut [StartupApp]) {
    apps.sort_by_cached_key(|app| app.program.name.to_lowercase());
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn run_value(name: &str, command: &str) -> StartupEntry {
        StartupEntry {
            source: StartupSource::UserRun,
            name: name.to_owned(),
            command: command.to_owned(),
            enabled: true,
            switchable: true,
            origin: Origin::Value(name.to_owned()),
        }
    }

    #[test]
    fn a_program_is_shown_by_its_description_or_else_by_its_entry() {
        let gone = StartupApp::of(run_value("Helper", r#""C:\nowhere\helper.exe" --quiet"#));
        assert_eq!(gone.program.name, "Helper");
        assert_eq!(gone.program.path, PathBuf::from(r"C:\nowhere\helper.exe"));
        assert_eq!(gone.publisher, None);
        // A program named alone is found where the Run dialog finds it.
        let host = StartupApp::of(run_value("Host", "rundll32.exe shell32.dll,Control_RunDLL"));
        assert!(host.program.path.is_absolute(), "{:?}", host.program.path);
        assert_ne!(host.program.name, "Host");
        assert!(host.publisher.is_some());
    }

    #[test]
    fn programs_are_listed_by_name_whatever_their_case() {
        let mut apps: Vec<StartupApp> = ["beta", "Alpha", "alpha"]
            .map(|name| StartupApp::of(run_value(name, r"C:\nowhere\x.exe")))
            .into();
        by_name(&mut apps);
        let names: Vec<&str> = apps.iter().map(|app| app.program.name.as_str()).collect();
        assert_eq!(names, ["Alpha", "alpha", "beta"]);
    }
}
