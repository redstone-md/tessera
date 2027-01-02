// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! How much of the machine each process takes.

#![allow(unsafe_code)]

use std::path::PathBuf;
use std::time::Duration;

use windows::Win32::Foundation::{CloseHandle, FILETIME};
use windows::Win32::System::ProcessStatus::{
    K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
    PROCESS_MEMORY_COUNTERS_EX2,
};
use windows::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
};

use super::RunningProcess;
use super::app_windows::executable_of;

/// What a process takes now.
#[derive(Clone, Debug)]
pub struct ProcessUse {
    pub id: u32,
    pub program: PathBuf,
    /// The bytes of memory that are its alone.
    pub memory: u64,
    /// How long the processors have worked for it since it started, one
    /// second of two of them counted as two.
    pub worked: Duration,
}

impl ProcessUse {
    /// What each process takes that may be asked, which those of the system
    /// may not. It asks every process: not for the thread of GPUI.
    pub fn all() -> Vec<Self> {
        { RunningProcess::all().into_iter() }
            .filter_map(|process| Self::of(process.id))
            .collect()
    }

    fn of(id: u32) -> Option<Self> {
        let program = executable_of(id)?;
        let [mut started, mut ended, mut kernel, mut user] = [FILETIME::default(); 4];
        let mut memory = PROCESS_MEMORY_COUNTERS_EX2::default();
        let size = |size: usize| size as u32;
        // SAFETY: what is filled outlives each call and is as large as the
        // call is told; the handle is closed before returning.
        let told = unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id).ok()?;
            let counters = (&raw mut memory).cast::<PROCESS_MEMORY_COUNTERS>();
            let newer = size(size_of::<PROCESS_MEMORY_COUNTERS_EX2>());
            // Before Windows 10 22H2 the longer form is refused; what the
            // process holds stands in for what of it is in memory.
            let held = K32GetProcessMemoryInfo(handle, counters, newer).as_bool() || {
                let older = size(size_of::<PROCESS_MEMORY_COUNTERS_EX>());
                let told = K32GetProcessMemoryInfo(handle, counters, older).as_bool();
                memory.PrivateWorkingSetSize = memory.PrivateUsage;
                told
            };
            let times = GetProcessTimes(
                handle,
                &raw mut started,
                &raw mut ended,
                &raw mut kernel,
                &raw mut user,
            );
            let _ = CloseHandle(handle);
            held && times.is_ok()
        };
        told.then(|| Self {
            id,
            program,
            memory: memory.PrivateWorkingSetSize as u64,
            worked: length(kernel) + length(user),
        })
    }
}

/// A length of time Windows counts in steps of 100 ns.
fn length(time: FILETIME) -> Duration {
    let steps = u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime);
    Duration::from_nanos(steps.saturating_mul(100))
}
