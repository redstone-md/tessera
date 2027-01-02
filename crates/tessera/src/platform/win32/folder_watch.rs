// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Watches on folders with `ReadDirectoryChangesW`: one that tells only
//! that something changed, for the desktop, and the reading it is made of,
//! which platform/win32/tree_watch.rs takes whole changes from.
#![allow(unsafe_code)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;

use anyhow::{Context as _, Result, bail};
use async_channel::{Receiver, Sender};
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_FAILED, WAIT_OBJECT_0};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OVERLAPPED, FILE_LIST_DIRECTORY,
    FILE_NOTIFY_CHANGE, FILE_NOTIFY_CHANGE_ATTRIBUTES, FILE_NOTIFY_CHANGE_DIR_NAME,
    FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SIZE,
    FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING, ReadDirectoryChangesW,
};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForMultipleObjects};
use windows::core::PCWSTR;

use super::shell_item::wide;

/// A watch on folders: something arrives on its receiver whenever what
/// one of them holds changes, until it is dropped. Changes come in bursts
/// (a copy of many files); the receiver holds at most one waiting.
pub struct FolderWatch {
    /// The event that ends the watching thread, which holds it too.
    stop: Arc<Event>,
}

/// An event of Windows, closed when the last holder lets go of it.
pub(super) struct Event(HANDLE);

// SAFETY: an event is a kernel object that any thread may set and wait
// for; it is closed once, by the last holder.
unsafe impl Send for Event {}
unsafe impl Sync for Event {}

impl Event {
    /// An event nobody set yet, which stays set once it is.
    pub(super) fn new() -> Result<Self> {
        // SAFETY: the event is made without a name, and closed when its
        // last holder lets go of it.
        unsafe { CreateEventW(None, true, false, PCWSTR::null()) }
            .map(Self)
            .context("the watch on a folder cannot be stopped")
    }

    pub(super) fn set(&self) {
        // SAFETY: the event is open while this holds it.
        let _ = unsafe { SetEvent(self.0) };
    }

    pub(super) fn handle(&self) -> HANDLE {
        self.0
    }
}

impl Drop for Event {
    fn drop(&mut self) {
        // SAFETY: the handle was made for this value and is closed once.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

impl FolderWatch {
    /// Watches `folders` on a thread of its own. A folder that cannot be
    /// opened is reported and left out; with none left, the watch fails.
    pub fn start(folders: &[PathBuf]) -> Result<(Self, Receiver<()>)> {
        let stop = Arc::new(Event::new()?);
        let mut watched = Vec::new();
        for folder in folders {
            match Watched::open(folder, false, FOLDER_CHANGES, CHANGES_BUFFER) {
                Ok(one) => watched.push(one),
                Err(error) => report!("{} is not watched: {error:#}", folder.display()),
            }
        }
        if watched.is_empty() {
            bail!("no folder of the desktop can be watched");
        }
        let (changed, told) = async_channel::bounded(1);
        let stopping = stop.clone();
        thread::Builder::new()
            .name("desktop watch".to_owned())
            .spawn(move || watch(watched, &stopping, &changed))
            .context("the watch on the desktop does not start")?;
        Ok((Self { stop }, told))
    }
}

impl Drop for FolderWatch {
    fn drop(&mut self) {
        self.stop.set();
    }
}

/// What a folder is watched for: whatever its list shows.
const FOLDER_CHANGES: FILE_NOTIFY_CHANGE = FILE_NOTIFY_CHANGE(
    FILE_NOTIFY_CHANGE_FILE_NAME.0
        | FILE_NOTIFY_CHANGE_DIR_NAME.0
        | FILE_NOTIFY_CHANGE_ATTRIBUTES.0
        | FILE_NOTIFY_CHANGE_SIZE.0
        | FILE_NOTIFY_CHANGE_LAST_WRITE.0,
);

/// How many bytes of changes a folder gives at once; more is told as an
/// overflow, which is a change all the same.
const CHANGES_BUFFER: usize = 16 * 1024;

/// A folder being watched, with the reading that waits for its changes.
pub(super) struct Watched {
    folder: HANDLE,
    /// Whether the folders in it are watched too, and for what.
    deep: bool,
    filter: FILE_NOTIFY_CHANGE,
    /// Where the changes are written, aligned as Windows wants them.
    buffer: Box<[u32]>,
    overlapped: Box<OVERLAPPED>,
}

// SAFETY: the handles are kernel handles, which any thread may use; the
// buffer and the structure are owned, and only the watching thread
// touches them once it has them.
unsafe impl Send for Watched {}

impl Watched {
    /// Opens `folder` to be watched for what `filter` names, with the
    /// folders in it where `deep`, `bytes` of changes at once.
    pub(super) fn open(
        folder: &Path,
        deep: bool,
        filter: FILE_NOTIFY_CHANGE,
        bytes: usize,
    ) -> Result<Self> {
        let name = wide(folder.as_os_str());
        // SAFETY: the name is NUL-terminated and outlives the calls; the
        // handles are closed when this is dropped.
        unsafe {
            let handle = CreateFileW(
                PCWSTR(name.as_ptr()),
                FILE_LIST_DIRECTORY.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED,
                None,
            )
            .context("the folder cannot be opened")?;
            let event = match CreateEventW(None, true, false, PCWSTR::null()) {
                Ok(event) => event,
                Err(error) => {
                    let _ = CloseHandle(handle);
                    return Err(error).context("the folder cannot be waited for");
                }
            };
            let overlapped = Box::new(OVERLAPPED {
                hEvent: event,
                ..Default::default()
            });
            Ok(Self {
                folder: handle,
                deep,
                filter,
                buffer: vec![0u32; bytes / 4].into_boxed_slice(),
                overlapped,
            })
        }
    }

    /// Asks for the next changes; they are waited for on the event.
    pub(super) fn arm(&mut self) -> Result<()> {
        // SAFETY: the buffer and the structure are boxed and live until
        // the reading is over, which `Drop` waits for after cancelling.
        unsafe {
            let event = self.overlapped.hEvent;
            *self.overlapped = OVERLAPPED {
                hEvent: event,
                ..Default::default()
            };
            ReadDirectoryChangesW(
                self.folder,
                self.buffer.as_mut_ptr().cast(),
                (self.buffer.len() * 4) as u32,
                self.deep,
                self.filter,
                None,
                Some(&raw mut *self.overlapped),
                None,
            )
        }
        .context("the changes of the folder cannot be read")
    }

    /// What is set once changes arrived.
    pub(super) fn event(&self) -> HANDLE {
        self.overlapped.hEvent
    }

    /// Ends the reading that arrived and gives how the changes are
    /// written: nothing where more changed than fits, and `None` where the
    /// folder went or cannot be reached.
    pub(super) fn finish(&mut self) -> Option<&[u32]> {
        let mut bytes = 0u32;
        // SAFETY: the structure is the one the reading was started with.
        unsafe {
            GetOverlappedResult(
                self.folder,
                &raw const *self.overlapped,
                &raw mut bytes,
                false,
            )
        }
        .ok()?;
        // A name of an odd number of letters ends in the middle of a number.
        let numbers = (bytes as usize).div_ceil(4);
        Some(&self.buffer[..numbers.min(self.buffer.len())])
    }
}

impl Drop for Watched {
    fn drop(&mut self) {
        let mut bytes = 0u32;
        // SAFETY: the reading is cancelled and waited for before the
        // buffer and the structure it writes to go; the handles are
        // closed once.
        unsafe {
            if CancelIoEx(self.folder, Some(&raw const *self.overlapped)).is_ok() {
                let _ = GetOverlappedResult(
                    self.folder,
                    &raw const *self.overlapped,
                    &raw mut bytes,
                    true,
                );
            }
            let _ = CloseHandle(self.overlapped.hEvent);
            let _ = CloseHandle(self.folder);
        }
    }
}

/// The body of the watching thread: tells `changed` whenever a folder of
/// `watched` changes, until the event `stop` is set.
fn watch(mut watched: Vec<Watched>, stop: &Event, changed: &Sender<()>) {
    let stop = stop.0;
    watched.retain_mut(|one| {
        one.arm()
            .inspect_err(|error| report!("a folder of the desktop is not watched: {error:#}"))
            .is_ok()
    });
    loop {
        let mut handles = vec![stop];
        handles.extend(watched.iter().map(|one| one.overlapped.hEvent));
        // SAFETY: every handle is open for as long as the wait lasts.
        let woken = unsafe { WaitForMultipleObjects(&handles, false, INFINITE) };
        if woken == WAIT_FAILED || woken == WAIT_OBJECT_0 || watched.is_empty() {
            break;
        }
        let index = (woken.0 - WAIT_OBJECT_0.0) as usize;
        let Some(one) = index.checked_sub(1).and_then(|at| watched.get_mut(at)) else {
            break;
        };
        // A change that waits to be read is enough.
        changed.try_send(()).ok();
        // A reading that failed tells that the folder went or cannot be
        // reached any more: it would fail again at once, round after
        // round. The folder is read once more above, and no longer
        // watched.
        if one.finish().is_none() {
            report!("a folder of the desktop is no longer watched: it cannot be reached");
            watched.remove(index - 1);
        } else if one.arm().is_err() {
            watched.remove(index - 1);
        }
        if changed.is_closed() {
            break;
        }
    }
}
