// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! Keeps the index: one thread that reads the kept names, walks the
//! folders a while after the start, and then sleeps until Windows tells
//! of a change.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender, TrySendError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use super::config::{Rules, SearchConfig, SearchEngine};
use super::names::Names;
use super::walk::{Arrival, walk};
use super::{INDEX, store};
use crate::platform::{TreeChange, TreeWatch, in_background};

/// How long after the start of Tessera the folders are walked where names
/// are kept from the time before, so that the session starts unhindered.
const AFTER_START: Duration = Duration::from_secs(45);

/// How long after changes were lost, as more came at once than Windows
/// keeps, the folders are walked anew, and how far apart two walks are.
const AFTER_LOSS: Duration = Duration::from_secs(60);
const BETWEEN_WALKS: Duration = Duration::from_secs(20 * 60);

/// How many changes wait at most, as while the folders are walked; more
/// count as lost.
const WAITING_MOST: usize = 20_000;

/// What the thread is told.
enum Told {
    Change(TreeChange),
    Stop,
}

/// The index being kept.
struct Running {
    config: SearchConfig,
    stop: Arc<AtomicBool>,
    tell: SyncSender<Told>,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        // Where the queue is full the thread is awake and sees the mark.
        self.tell.try_send(Told::Stop).ok();
    }
}

static RUNNING: Mutex<Option<Running>> = Mutex::new(None);

/// Has the index be kept as `config` says.
pub fn configure(config: &SearchConfig) {
    let mut running = RUNNING.lock().unwrap_or_else(PoisonError::into_inner);
    let wanted = config.engine == SearchEngine::Own;
    match &*running {
        Some(now) if wanted && now.config == *config => return,
        None if !wanted => return,
        _ => {}
    }
    *running = None;
    *INDEX.write().unwrap_or_else(PoisonError::into_inner) = None;
    if !wanted {
        store::forget();
        return;
    }
    let (tell, told) = mpsc::sync_channel(WAITING_MOST);
    let stop = Arc::new(AtomicBool::new(false));
    let keeper = Keeper {
        rules: config.rules(),
        config: config.clone(),
        roots: Vec::new(),
        stop: stop.clone(),
        lost: Arc::new(AtomicBool::new(false)),
    };
    let telling = tell.clone();
    let started = thread::Builder::new()
        .name("file index".to_owned())
        .spawn(move || keeper.run(&telling, &told));
    match started {
        Ok(_) => {
            *running = Some(Running {
                config: config.clone(),
                stop,
                tell,
            });
        }
        Err(error) => report!("the files are not indexed: {error}"),
    }
}

struct Keeper {
    config: SearchConfig,
    rules: Rules,
    roots: Vec<PathBuf>,
    stop: Arc<AtomicBool>,
    /// Whether changes were lost since the last walk.
    lost: Arc<AtomicBool>,
}

impl Keeper {
    fn run(mut self, tell: &SyncSender<Told>, told: &Receiver<Told>) {
        in_background();
        self.roots = self.config.roots();
        let mut due = Instant::now();
        if let Some(names) = store::read(&self.config) {
            self.publish(names);
            due += AFTER_START;
        } else {
            self.begin_at_home();
        }
        // The watch begins first, so that nothing changes unseen between
        // the walk and it.
        let _watch = self.watch(tell);
        let mut due = Some(due);
        while !self.stopped() {
            let change = match due.map(|due| due.saturating_duration_since(Instant::now())) {
                Some(Duration::ZERO) => {
                    self.walk();
                    due = None;
                    // What is waiting came during the walk; it is taken
                    // in below.
                    continue;
                }
                Some(wait) => told.recv_timeout(wait),
                None => told.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match change {
                Ok(Told::Change(change)) => {
                    if self.take(change) && due.is_none() {
                        due = Some(Instant::now() + BETWEEN_WALKS);
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Ok(Told::Stop) | Err(RecvTimeoutError::Disconnected) => return,
            }
            if self.lost.swap(false, Ordering::AcqRel) && due.is_none() {
                due = Some(Instant::now() + AFTER_LOSS);
            }
        }
    }

    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Acquire)
    }

    fn watch(&self, tell: &SyncSender<Told>) -> Option<TreeWatch> {
        let (rules, lost, tell) = (self.rules.clone(), self.lost.clone(), tell.clone());
        let take = move |change: TreeChange| {
            // Programs write where nobody looks all the time.
            if change.path().is_some_and(|path| rules.closes_around(path)) {
                return;
            }
            if change.path().is_none() {
                lost.store(true, Ordering::Release);
            }
            if let Err(TrySendError::Full(_)) = tell.try_send(Told::Change(change)) {
                lost.store(true, Ordering::Release);
            }
        };
        TreeWatch::start(&self.roots, take)
            .inspect_err(|error| report!("new files are found after a restart only: {error:#}"))
            .ok()
    }

    /// Has the files of the user be found while the drives are walked for
    /// the first time.
    fn begin_at_home(&self) {
        let home = std::env::var_os("USERPROFILE").map(PathBuf::from);
        let held = |home: &PathBuf| { self.roots.iter() }.any(|root| home.starts_with(root));
        let Some(home) = home.filter(held) else {
            return;
        };
        if let Some(names) = walk(&[home], &self.rules, &|| self.stopped()) {
            self.publish(names);
        }
    }

    fn walk(&self) {
        let Some(names) = walk(&self.roots, &self.rules, &|| self.stopped()) else {
            return;
        };
        if let Err(error) = store::write(&names, &self.config) {
            report!("the index of files is not kept: {error:#}");
        }
        self.publish(names);
    }

    /// Has the search find `names`, unless the index was given up since.
    fn publish(&self, names: Names) {
        let mut index = INDEX.write().unwrap_or_else(PoisonError::into_inner);
        if !self.stopped() {
            *index = Some(names);
        }
    }

    /// Takes `change` in; says whether so much went that a walk is worth
    /// it.
    fn take(&self, change: TreeChange) -> bool {
        // The disk is read before the searches are held up.
        let came = match &change {
            TreeChange::Came(path) => Arrival::read(path.clone(), &self.rules, &|| self.stopped()),
            _ => None,
        };
        let mut index = INDEX.write().unwrap_or_else(PoisonError::into_inner);
        let Some(names) = index.as_mut().filter(|_| !self.stopped()) else {
            return false;
        };
        match change {
            TreeChange::Came(_) => {
                if let Some(came) = came {
                    came.join(names);
                }
            }
            TreeChange::Went(path) => {
                if let Some(at) = names.place(&path) {
                    names.remove(at);
                }
            }
            TreeChange::Lost => {}
        }
        names.is_worn()
    }
}
