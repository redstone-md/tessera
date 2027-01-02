// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Tells what comes and goes anywhere below some folders, as whole
//! drives, by name.
#![allow(unsafe_code)]

use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;

use anyhow::{Context as _, Result, bail};
use windows::Win32::Foundation::{WAIT_FAILED, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows::Win32::Storage::FileSystem::{
    FILE_ACTION_ADDED, FILE_ACTION_REMOVED, FILE_ACTION_RENAMED_NEW_NAME,
    FILE_ACTION_RENAMED_OLD_NAME, FILE_NOTIFY_CHANGE, FILE_NOTIFY_CHANGE_DIR_NAME,
    FILE_NOTIFY_CHANGE_FILE_NAME, GetDriveTypeW, GetLogicalDrives,
};
use windows::Win32::System::Threading::{
    GetCurrentThread, INFINITE, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN,
    WaitForMultipleObjects, WaitForSingleObject,
};
use windows::core::HSTRING;

use super::folder_watch::{Event, Watched};

/// What `GetDriveTypeW` answers for a drive built in.
const DRIVE_FIXED: u32 = 3;

/// The most bytes of changes a network drive gives at once; drives of the
/// computer may give more, which takes a burst of some thousand names.
const CHANGES_BUFFER: usize = 256 * 1024;
const CHANGES_BUFFER_REMOTE: usize = 60 * 1024;

/// How long changes gather before they are read, so that programs that
/// write all the time wake the watch twice a second at most.
const GATHERING: u32 = 500;

/// Something that happened below a watched folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TreeChange {
    Came(PathBuf),
    Went(PathBuf),
    /// More happened than could be told, or a folder is watched no more.
    Lost,
}

impl TreeChange {
    pub fn path(&self) -> Option<&Path> {
        match self {
            Self::Came(path) | Self::Went(path) => Some(path),
            Self::Lost => None,
        }
    }
}

/// A watch on all that lies below some folders, until it is dropped.
pub struct TreeWatch {
    stop: Arc<Event>,
}

impl TreeWatch {
    /// Watches `roots` on a thread of its own, which calls `take` with
    /// every change. A root that cannot be watched is reported and left
    /// out; with none left, the watch fails.
    pub fn start(roots: &[PathBuf], take: impl Fn(TreeChange) + Send + 'static) -> Result<Self> {
        let filter =
            FILE_NOTIFY_CHANGE(FILE_NOTIFY_CHANGE_FILE_NAME.0 | FILE_NOTIFY_CHANGE_DIR_NAME.0);
        let mut watched = Vec::new();
        for root in roots {
            let begun = [CHANGES_BUFFER, CHANGES_BUFFER_REMOTE]
                .into_iter()
                .find_map(|bytes| {
                    let mut one = Watched::open(root, true, filter, bytes).ok()?;
                    one.arm().ok()?;
                    Some(one)
                });
            match begun {
                Some(one) => watched.push((root.clone(), one)),
                None => report!("{} is not watched for new files", root.display()),
            }
        }
        if watched.is_empty() {
            bail!("no folder can be watched");
        }
        let stop = Arc::new(Event::new()?);
        let stopping = stop.clone();
        thread::Builder::new()
            .name("file watch".to_owned())
            .spawn(move || watch(watched, &stopping, &take))
            .context("the watch on files does not start")?;
        Ok(Self { stop })
    }
}

impl Drop for TreeWatch {
    fn drop(&mut self) {
        self.stop.set();
    }
}

fn watch(mut watched: Vec<(PathBuf, Watched)>, stop: &Event, take: &impl Fn(TreeChange)) {
    while !watched.is_empty() {
        let mut handles = vec![stop.handle()];
        handles.extend(watched.iter().map(|(_, one)| one.event()));
        // SAFETY: every handle is open for as long as the waits last.
        let woken = unsafe {
            let woken = WaitForMultipleObjects(&handles, false, INFINITE);
            if woken == WAIT_FAILED
                || woken == WAIT_OBJECT_0
                || WaitForSingleObject(stop.handle(), GATHERING) != WAIT_TIMEOUT
            {
                return;
            }
            woken
        };
        let index = (woken.0 - WAIT_OBJECT_0.0) as usize - 1;
        let Some((root, one)) = watched.get_mut(index) else {
            return;
        };
        let reached = match one.finish() {
            Some([]) => {
                take(TreeChange::Lost);
                true
            }
            Some(written) => {
                changes(root, written).into_iter().for_each(take);
                true
            }
            None => false,
        };
        if !reached || one.arm().is_err() {
            // A drive that was taken away is not worth a word.
            watched.remove(index);
            take(TreeChange::Lost);
        }
    }
}

/// The changes as `FILE_NOTIFY_INFORMATION` writes them below `root`:
/// where the next one begins, what happened, the length of the name in
/// bytes, and the name.
fn changes(root: &Path, written: &[u32]) -> Vec<TreeChange> {
    let mut changes = Vec::new();
    let mut rest = written;
    while let [next, action, length, name @ ..] = rest {
        let letters: Vec<u16> = { name.iter() }
            .flat_map(|pair| [*pair as u16, (*pair >> 16) as u16])
            .take(*length as usize / 2)
            .collect();
        let path = root.join(OsString::from_wide(&letters));
        if *action == FILE_ACTION_ADDED.0 || *action == FILE_ACTION_RENAMED_NEW_NAME.0 {
            changes.push(TreeChange::Came(path));
        } else if *action == FILE_ACTION_REMOVED.0 || *action == FILE_ACTION_RENAMED_OLD_NAME.0 {
            changes.push(TreeChange::Went(path));
        }
        match rest.get(*next as usize / 4..) {
            Some(following) if *next > 0 => rest = following,
            _ => break,
        }
    }
    changes
}

/// The roots of the drives built into the computer, as `C:\`.
pub fn fixed_drives() -> Vec<PathBuf> {
    // SAFETY: the call only reads which letters name drives.
    let letters = unsafe { GetLogicalDrives() };
    { (b'A'..=b'Z').enumerate() }
        .filter(|(place, _)| letters & (1 << place) != 0)
        .map(|(_, letter)| format!("{}:\\", letter as char))
        // SAFETY: the name is NUL-terminated and outlives the call.
        .filter(|root| unsafe { GetDriveTypeW(&HSTRING::from(root.as_str())) } == DRIVE_FIXED)
        .map(PathBuf::from)
        .collect()
}

/// Has the calling thread give way to all others from now on, at the
/// processor and at the drives.
pub fn in_background() {
    // SAFETY: the handle names the calling thread and needs no closing.
    let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) };
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::mpsc;
    use std::time::Duration;

    use super::*;

    #[test]
    fn a_file_in_a_folder_made_later_is_told_of() {
        let root = std::env::temp_dir().join(format!("tessera-tree-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let (tell, told) = mpsc::channel();
        let watch = TreeWatch::start(std::slice::from_ref(&root), move |change| {
            tell.send(change).ok();
        });
        let _watch = watch.unwrap();
        let next = || told.recv_timeout(Duration::from_secs(10)).ok();

        let folder = root.join("made later");
        fs::create_dir(&folder).unwrap();
        assert_eq!(next(), Some(TreeChange::Came(folder.clone())));
        let file = folder.join("file.txt");
        fs::write(&file, "x").unwrap();
        assert_eq!(next(), Some(TreeChange::Came(file.clone())));
        fs::remove_file(&file).unwrap();
        assert_eq!(next(), Some(TreeChange::Went(file)));
        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn changes_are_read_one_after_another() {
        let mut written = Vec::new();
        for (action, name, last) in [(1u32, "a.txt", false), (4, "dir\\b", true)] {
            let letters: Vec<u16> = name.encode_utf16().collect();
            let mut pairs: Vec<u32> = { letters.chunks(2) }
                .map(|pair| u32::from(pair[0]) | u32::from(*pair.get(1).unwrap_or(&0)) << 16)
                .collect();
            let next = if last {
                0
            } else {
                (3 + pairs.len()) as u32 * 4
            };
            written.extend([next, action, letters.len() as u32 * 2]);
            written.append(&mut pairs);
        }
        assert_eq!(
            changes(Path::new("D:\\"), &written),
            [
                TreeChange::Came(PathBuf::from("D:\\a.txt")),
                TreeChange::Went(PathBuf::from("D:\\dir\\b")),
            ]
        );
    }
}
