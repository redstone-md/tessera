// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! The Windows key pressed and released by itself, which Windows answers
//! with its Start menu unless another key went down in between.
//!
//! A low-level keyboard hook sees every key in this process, without any
//! code entering another one. It lets every key through, so combinations
//! with the Windows key stay what they are; a press of the key alone gets
//! a key nothing listens to pressed inside it, which is what keeps Windows
//! from opening its menu.
//!
//! While the key is taken over, Ctrl+Esc, which Windows answers with the
//! same menu, is answered as the key pressed by itself.
//!
//! The same hook takes the key combinations Windows keeps to itself, such
//! as Alt+Tab, which it gives to no program that asks for them: the key
//! that completes one is not passed on, and the combination is reported.
//!
//! Where it is asked to, the hook also takes Alt+F4 while the desktop is
//! in front, which Explorer answers with the dialog to shut down; Alt+F4
//! anywhere else still closes a window.
//!
//! While a combination is being recorded and a window of Tessera is in
//! front, the hook keeps the next key pressed from everyone and reports
//! it with the keys held, so that a combination Tessera or Windows holds
//! is recorded like any other, whatever the keyboard layout.
//!
//! The hook has a thread of its own: Windows passes a key on without
//! asking when the thread of a hook is busy for a fraction of a second,
//! and the thread that draws sometimes is.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock, mpsc};
use std::thread;

use anyhow::{Context, anyhow};
use async_channel::{Receiver, Sender};

use super::hotkeys::{Hotkey, Modifiers, key_name};
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::{GetCurrentProcessId, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_CONTROL, VK_ESCAPE, VK_F4, VK_LCONTROL, VK_LMENU,
    VK_LSHIFT, VK_LWIN, VK_MENU, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetClassNameW, GetDesktopWindow, GetForegroundWindow, GetMessageW,
    GetShellWindow, GetWindowThreadProcessId, HC_ACTION, KBDLLHOOKSTRUCT, MSG, PostThreadMessageW,
    SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_KEYDOWN, WM_QUIT, WM_SYSKEYDOWN,
};

/// A key code no keyboard has and no program listens to.
const UNASSIGNED_KEY: VIRTUAL_KEY = VIRTUAL_KEY(0xe8);

/// What marks the key presses made here, so that the hook leaves them out.
pub(super) const MADE_HERE: usize = 0x5445_5353;

/// Whether the Windows key is down and nothing else was pressed since.
#[derive(Debug, Default)]
struct LonePress {
    held: bool,
    alone: bool,
}

impl LonePress {
    /// Takes in that a key went down or up: the Windows key if `windows`,
    /// with a modifier key held at that moment if `modified`. The answer
    /// is whether this ends a press of the Windows key by itself.
    fn key(&mut self, windows: bool, down: bool, modified: bool) -> bool {
        match (windows, down) {
            // A key held down repeats, which starts nothing new.
            (true, true) if !self.held => {
                self.held = true;
                self.alone = !modified;
                false
            }
            (true, true) => false,
            (true, false) => {
                let alone = self.held && self.alone;
                *self = Self::default();
                alone
            }
            (false, true) => {
                self.alone = false;
                false
            }
            (false, false) => false,
        }
    }

    /// Takes in that a key went down that is passed on to no one.
    fn joined(&mut self) {
        self.alone = false;
    }
}

static PRESS: Mutex<LonePress> = Mutex::new(LonePress {
    held: false,
    alone: false,
});
/// Whether the Windows key is taken over.
static WINDOWS_KEY: AtomicBool = AtomicBool::new(false);
/// The combinations taken from Windows.
static TAKEN: Mutex<Vec<Hotkey>> = Mutex::new(Vec::new());
/// The key of a taken combination that went down and was not passed on,
/// so that its going up is not passed on either; zero when there is none.
static SWALLOWED: AtomicU32 = AtomicU32::new(0);
/// Whether the keys of [`ChoiceKey`] are taken, whatever else is held.
static CHOOSING: AtomicBool = AtomicBool::new(false);
/// Whether Alt+F4 on the desktop is taken.
static DESKTOP_CLOSE: AtomicBool = AtomicBool::new(false);
/// Whether a combination is being recorded.
static RECORDING: AtomicBool = AtomicBool::new(false);
/// The thread that has the hook, or zero while there is no hook.
static WATCHER: AtomicU32 = AtomicU32::new(0);
static PRESSED: OnceLock<(Sender<()>, Receiver<()>)> = OnceLock::new();

fn pressed() -> &'static (Sender<()>, Receiver<()>) {
    PRESSED.get_or_init(|| async_channel::bounded(1))
}

/// The Windows key as something Tessera answers instead of Windows.
pub struct WindowsKey;

impl WindowsKey {
    /// Where a message arrives whenever the key was pressed by itself
    /// while it is taken over.
    pub fn presses() -> Receiver<()> {
        pressed().1.clone()
    }

    /// Takes the key over if `taken`, and gives it back to Windows
    /// otherwise.
    pub fn take_over(taken: bool) -> anyhow::Result<()> {
        WINDOWS_KEY.store(taken, Ordering::Relaxed);
        if !taken && let Ok(mut press) = PRESS.lock() {
            *press = LonePress::default();
        }
        watch_while_needed()
    }
}

fn taken_presses() -> &'static (Sender<u32>, Receiver<u32>) {
    static PRESSED: OnceLock<(Sender<u32>, Receiver<u32>)> = OnceLock::new();
    PRESSED.get_or_init(|| async_channel::bounded(8))
}

/// A key that moves through a choice on the screen, confirms it or calls
/// it off, or that does something to what is chosen or typed there:
/// Delete and Backspace, which are taken so that they do not reach the
/// window in front when the choice did not get the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChoiceKey {
    Escape,
    Enter,
    Left,
    Up,
    Right,
    Down,
    Delete,
    Backspace,
}

impl ChoiceKey {
    fn of(key: u16) -> Option<Self> {
        Some(match key {
            0x1B => Self::Escape,
            0x0D => Self::Enter,
            0x25 => Self::Left,
            0x26 => Self::Up,
            0x27 => Self::Right,
            0x28 => Self::Down,
            0x2E => Self::Delete,
            0x08 => Self::Backspace,
            _ => return None,
        })
    }
}

fn choice_presses() -> &'static (Sender<ChoiceKey>, Receiver<ChoiceKey>) {
    static PRESSED: OnceLock<(Sender<ChoiceKey>, Receiver<ChoiceKey>)> = OnceLock::new();
    PRESSED.get_or_init(|| async_channel::bounded(8))
}

fn close_presses() -> &'static (Sender<()>, Receiver<()>) {
    static PRESSED: OnceLock<(Sender<()>, Receiver<()>)> = OnceLock::new();
    PRESSED.get_or_init(|| async_channel::bounded(1))
}

/// The classes of the windows that are the desktop: that of Explorer and
/// the one behind its icons, which a shell may make as well.
const DESKTOP_CLASSES: [&str; 3] = ["Progman", "WorkerW", super::desktop_folder::LAYER_CLASS];

/// Alt+F4 pressed while the desktop is in front: no window, the desktop
/// window of Windows or of the shell, or one of [`DESKTOP_CLASSES`].
pub struct DesktopClose;

impl DesktopClose {
    /// Where a message arrives whenever Alt+F4 is pressed on the desktop
    /// while it is taken.
    pub fn presses() -> Receiver<()> {
        close_presses().1.clone()
    }

    /// Takes Alt+F4 on the desktop from Windows if `taken`, and leaves it
    /// to Windows otherwise.
    pub fn take(taken: bool) -> anyhow::Result<()> {
        DESKTOP_CLOSE.store(taken, Ordering::Relaxed);
        watch_while_needed()
    }
}

/// Key combinations Windows keeps to itself, taken from it.
pub struct TakenKeys;

impl TakenKeys {
    /// Where the number of a taken combination arrives whenever it is
    /// pressed.
    pub fn presses() -> Receiver<u32> {
        taken_presses().1.clone()
    }

    /// Where a key of [`ChoiceKey`] arrives whenever it is pressed while
    /// those are taken.
    pub fn choice_presses() -> Receiver<ChoiceKey> {
        choice_presses().1.clone()
    }

    /// Takes the keys of [`ChoiceKey`] from every program if `taken`,
    /// whatever else is held, and gives them back otherwise. They are to
    /// be taken only while a choice is on the screen.
    pub fn take_choice(taken: bool) -> anyhow::Result<()> {
        CHOOSING.store(taken, Ordering::Relaxed);
        watch_while_needed()
    }

    /// Takes the combinations `keys` from Windows, and gives back the ones
    /// taken before that are not among them.
    pub fn set(keys: Vec<Hotkey>) -> anyhow::Result<()> {
        match TAKEN.lock() {
            Ok(mut taken) => *taken = keys,
            Err(_) => return Err(anyhow!("the taken keys are out of reach")),
        }
        watch_while_needed()
    }
}

/// What a key pressed while a combination is recorded makes of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Recorded {
    /// The key named `key`, as a combination names it, pressed while
    /// `held` were down.
    Combination { held: Modifiers, key: String },
    /// A key that makes no combination, and the recording goes on: one
    /// pressed by itself or with Shift alone where it types, which would
    /// take the typing of a character from every program, or one a
    /// combination cannot name.
    Lone,
    /// Esc pressed by itself, which records nothing.
    CalledOff,
}

impl Recorded {
    /// What the key of the virtual-key code `key` going down while `held`
    /// are down records.
    fn of(held: Modifiers, key: u16) -> Self {
        let alone = held == Modifiers::default();
        if alone && key == VK_ESCAPE.0 {
            return Self::CalledOff;
        }
        let Some(name) = u8::try_from(key).ok().and_then(key_name) else {
            return Self::Lone;
        };
        let shift = Modifiers {
            shift: true,
            ..Modifiers::default()
        };
        if alone || (held == shift && types(&name)) {
            return Self::Lone;
        }
        Self::Combination { held, key: name }
    }

    /// Whether the recording ends with this.
    fn ends(&self) -> bool {
        *self != Self::Lone
    }
}

/// Whether the key a combination calls `name` types a character.
fn types(name: &str) -> bool {
    name.len() == 1 || ["space", "period", "comma", "plus", "minus", "backquote"].contains(&name)
}

fn recordings() -> &'static (Sender<Recorded>, Receiver<Recorded>) {
    static RECORDED: OnceLock<(Sender<Recorded>, Receiver<Recorded>)> = OnceLock::new();
    // A key that ends the recording never waits behind another.
    RECORDED.get_or_init(async_channel::unbounded)
}

/// The recording of one key combination, which ends with the first one
/// pressed, with Esc pressed by itself, or when this is dropped.
pub struct KeyRecording;

impl KeyRecording {
    /// Starts recording; each key pressed arrives at the receiver, until
    /// one ends it.
    pub fn start() -> anyhow::Result<(Self, Receiver<Recorded>)> {
        let receiver = recordings().1.clone();
        // A recording before that nobody waited for is over.
        while receiver.try_recv().is_ok() {}
        RECORDING.store(true, Ordering::Relaxed);
        watch_while_needed()?;
        Ok((Self, receiver))
    }
}

impl Drop for KeyRecording {
    fn drop(&mut self) {
        RECORDING.store(false, Ordering::Relaxed);
        if let Err(error) = watch_while_needed() {
            report!("the keyboard is still watched: {error:#}");
        }
    }
}

/// Whether a window of Tessera is in front.
fn own_window_in_front() -> bool {
    let mut process = 0;
    // SAFETY: the calls only read system state; `process` outlives the
    // call that writes it.
    unsafe {
        GetWindowThreadProcessId(GetForegroundWindow(), Some(&raw mut process));
        process == GetCurrentProcessId()
    }
}

/// Whether `key` is one that is held for a combination.
fn is_modifier(key: VIRTUAL_KEY) -> bool {
    [
        VK_SHIFT,
        VK_LSHIFT,
        VK_RSHIFT,
        VK_CONTROL,
        VK_LCONTROL,
        VK_RCONTROL,
        VK_MENU,
        VK_LMENU,
        VK_RMENU,
        VK_LWIN,
        VK_RWIN,
    ]
    .contains(&key)
}

/// Whether the key that went down is kept from everyone while a
/// combination is recorded and a window of Tessera is in front: every key
/// but those held for one. It is reported, and a combination or Esc ends
/// the recording.
fn recording_key(key: VIRTUAL_KEY, down: bool) -> bool {
    if !down || is_modifier(key) || !RECORDING.load(Ordering::Relaxed) || !own_window_in_front() {
        return false;
    }
    let held = Modifiers::down_now();
    if held.windows {
        // Windows does not see the key, and would take the Windows key
        // for pressed by itself.
        if let Ok(mut press) = PRESS.lock() {
            press.joined();
        }
        press_unassigned_key();
    }
    SWALLOWED.store(u32::from(key.0), Ordering::Relaxed);
    let recorded = Recorded::of(held, key.0);
    if recorded.ends() {
        RECORDING.store(false, Ordering::Relaxed);
    }
    recordings().0.try_send(recorded).ok();
    true
}

/// Sets the hook while something needs it and removes it otherwise.
fn watch_while_needed() -> anyhow::Result<()> {
    let needed = WINDOWS_KEY.load(Ordering::Relaxed)
        || CHOOSING.load(Ordering::Relaxed)
        || DESKTOP_CLOSE.load(Ordering::Relaxed)
        || RECORDING.load(Ordering::Relaxed)
        || TAKEN.lock().is_ok_and(|taken| !taken.is_empty());
    let watcher = WATCHER.load(Ordering::Relaxed);
    match (needed, watcher != 0) {
        (true, false) => {
            let (ready, started) = mpsc::channel();
            thread::Builder::new()
                .name("keyboard".to_owned())
                .spawn(move || watch(&ready))
                .context("the thread that watches the keyboard did not start")?;
            let watcher = started
                .recv()
                .map_err(|_| anyhow!("the thread that watches the keyboard ended"))??;
            WATCHER.store(watcher, Ordering::Relaxed);
        }
        (false, true) => {
            WATCHER.store(0, Ordering::Relaxed);
            // SAFETY: posting to a thread that has ended fails without
            // side effects.
            unsafe { PostThreadMessageW(watcher, WM_QUIT, WPARAM(0), LPARAM(0)) }?;
        }
        _ => {}
    }
    Ok(())
}

/// The taken combination among `taken` that `key` completes while `held`
/// are down: the keys to hold are those and no others.
fn completed(taken: &[Hotkey], key: u16, held: Modifiers) -> Option<u32> {
    let complete = |hotkey: &&Hotkey| u16::from(hotkey.key) == key && hotkey.modifiers == held;
    taken.iter().find(complete).map(|hotkey| hotkey.id)
}

/// Whether the key that went down or up belongs to a taken combination
/// and is not to be passed on; a combination that is completed is
/// reported.
fn taken_key(key: VIRTUAL_KEY, down: bool) -> bool {
    let code = u32::from(key.0);
    if !down {
        let swallowed = SWALLOWED.compare_exchange(code, 0, Ordering::Relaxed, Ordering::Relaxed);
        return swallowed.is_ok();
    }
    if CHOOSING.load(Ordering::Relaxed)
        && let Some(choice) = ChoiceKey::of(key.0)
    {
        SWALLOWED.store(code, Ordering::Relaxed);
        choice_presses().0.try_send(choice).ok();
        return true;
    }
    let Ok(taken) = TAKEN.lock() else {
        return false;
    };
    if taken.is_empty() {
        return false;
    }
    let held = Modifiers::down_now();
    let Some(id) = completed(&taken, key.0, held) else {
        return false;
    };
    if held.windows {
        // Windows does not see the key that is kept from it, and would
        // take the Windows key for pressed by itself.
        if let Ok(mut press) = PRESS.lock() {
            press.joined();
        }
        press_unassigned_key();
    }
    SWALLOWED.store(code, Ordering::Relaxed);
    // Presses that still wait to be answered are enough.
    taken_presses().0.try_send(id).ok();
    true
}

/// Whether `held` and the key `key` going down make Ctrl+Esc, which
/// Windows answers with its Start menu as it answers the Windows key by
/// itself.
fn is_start_combination(key: u16, held: Modifiers) -> bool {
    let control = Modifiers {
        control: true,
        ..Modifiers::default()
    };
    key == VK_ESCAPE.0 && held == control
}

/// Whether the key that went down or up is the Esc of Ctrl+Esc while the
/// Windows key is taken over, which is then answered as the key pressed
/// by itself and not passed on. A taken combination of Ctrl+Esc was
/// answered before this is asked.
fn start_key(key: VIRTUAL_KEY, down: bool) -> bool {
    if !down || !WINDOWS_KEY.load(Ordering::Relaxed) {
        return false;
    }
    if !is_start_combination(key.0, Modifiers::down_now()) {
        return false;
    }
    SWALLOWED.store(u32::from(key.0), Ordering::Relaxed);
    // A press that is still waiting to be answered is enough.
    pressed().0.try_send(()).ok();
    true
}

/// Whether `held` and the key `key` going down make Alt+F4.
fn is_close_combination(key: u16, held: Modifiers) -> bool {
    let alt = Modifiers {
        alt: true,
        ..Modifiers::default()
    };
    key == VK_F4.0 && held == alt
}

/// Whether the desktop is in front: no window, or a window that is the
/// desktop.
fn desktop_in_front() -> bool {
    // SAFETY: the calls only read system state; the buffer outlives the
    // call that writes no more than its length.
    unsafe {
        let window = GetForegroundWindow();
        if window.is_invalid() || window == GetDesktopWindow() || window == GetShellWindow() {
            return true;
        }
        let mut class = [0u16; 16];
        let length = GetClassNameW(window, &mut class).max(0) as usize;
        let class = String::from_utf16_lossy(&class[..length]);
        DESKTOP_CLASSES.contains(&class.as_str())
    }
}

/// Whether the key that went down is the F4 of Alt+F4 on the desktop
/// while that is taken, which is then reported and not passed on. A taken
/// combination of Alt+F4 was answered before this is asked.
fn desktop_close_key(key: VIRTUAL_KEY, down: bool) -> bool {
    if !down || !DESKTOP_CLOSE.load(Ordering::Relaxed) {
        return false;
    }
    if !is_close_combination(key.0, Modifiers::down_now()) || !desktop_in_front() {
        return false;
    }
    SWALLOWED.store(u32::from(key.0), Ordering::Relaxed);
    // A press that is still waiting to be answered is enough.
    close_presses().0.try_send(()).ok();
    true
}

/// Sets the hook, tells `ready` which thread this is or why there is no
/// hook, and handles what Windows sends that thread until it is told to
/// quit, when the hook is removed.
fn watch(ready: &mpsc::Sender<windows::core::Result<u32>>) {
    // SAFETY: `key_event` is a function of this program, which is never
    // unloaded; a low-level hook is called in this process and injects no
    // module anywhere.
    let hook = match unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(key_event), None, 0) } {
        Ok(hook) => hook,
        Err(error) => {
            ready.send(Err(error)).ok();
            return;
        }
    };
    // SAFETY: the call only reads which thread this is.
    ready.send(Ok(unsafe { GetCurrentThreadId() })).ok();
    let mut message = MSG::default();
    // SAFETY: `message` outlives the calls that fill it. Windows calls the
    // hook from inside them; a failure ends the loop like a request to quit.
    while unsafe { GetMessageW(&raw mut message, None, 0, 0) }.0 > 0 {}
    // SAFETY: the handle is the one the hook was set with above.
    if let Err(error) = unsafe { UnhookWindowsHookEx(hook) } {
        report!("the keyboard is still watched: {error:#}");
    }
}

fn modifier_held() -> bool {
    [VK_SHIFT, VK_CONTROL, VK_MENU].into_iter().any(|key| {
        // SAFETY: the call only reads the state of the keyboard.
        unsafe { GetAsyncKeyState(key.0.into()) < 0 }
    })
}

/// Presses and releases the key nothing listens to. Windows takes it in
/// before the key that is being handled, so the Windows key is no longer
/// alone when it comes up.
pub(super) fn press_unassigned_key() {
    press_key(UNASSIGNED_KEY);
}

/// Presses and releases `key` as the keyboard would, marked as made here
/// so that the hook lets it through untouched.
pub(super) fn press_key(key: VIRTUAL_KEY) {
    let event = |flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                dwFlags: flags,
                dwExtraInfo: MADE_HERE,
                ..Default::default()
            },
        },
    };
    let events = [event(KEYBD_EVENT_FLAGS(0)), event(KEYEVENTF_KEYUP)];
    // SAFETY: the events outlive the call, which copies them.
    unsafe {
        SendInput(&events, size_of::<INPUT>() as i32);
    }
}

unsafe extern "system" fn key_event(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        // SAFETY: for this code Windows passes a pointer to the key event,
        // which is valid for the duration of the call.
        let event = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        if event.dwExtraInfo != MADE_HERE {
            let key = VIRTUAL_KEY(event.vkCode as u16);
            let windows = key == VK_LWIN || key == VK_RWIN;
            let down = matches!(wparam.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
            if recording_key(key, down)
                || taken_key(key, down)
                || start_key(key, down)
                || desktop_close_key(key, down)
            {
                return LRESULT(1);
            }
            let modified = windows && down && modifier_held();
            let alone = WINDOWS_KEY.load(Ordering::Relaxed)
                && PRESS
                    .lock()
                    .is_ok_and(|mut press| press.key(windows, down, modified));
            if alone {
                press_unassigned_key();
                // A press that is still waiting to be answered is enough.
                pressed().0.try_send(()).ok();
            }
        }
    }
    // SAFETY: the arguments are passed on as they came.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_taken_combination_is_completed_with_exactly_its_keys_held() {
        let taken = [
            Hotkey::parse(7, "alt+tab").unwrap(),
            Hotkey::parse(8, "alt+shift+tab").unwrap(),
        ];
        let held = |text| Modifiers::parse(text).unwrap();
        assert_eq!(completed(&taken, 0x09, held("alt")), Some(7));
        assert_eq!(completed(&taken, 0x09, held("alt+shift")), Some(8));
        assert_eq!(completed(&taken, 0x09, held("ctrl+alt")), None);
        assert_eq!(completed(&taken, 0x09, Modifiers::default()), None);
        assert_eq!(completed(&taken, 0x20, held("alt")), None);
    }

    #[test]
    fn only_the_keys_of_a_choice_are_such() {
        assert_eq!(ChoiceKey::of(0x1B), Some(ChoiceKey::Escape));
        assert_eq!(ChoiceKey::of(0x28), Some(ChoiceKey::Down));
        assert_eq!(ChoiceKey::of(0x2E), Some(ChoiceKey::Delete));
        assert_eq!(ChoiceKey::of(0x09), None);
    }

    #[test]
    fn a_named_key_pressed_with_keys_held_is_recorded_and_esc_alone_calls_it_off() {
        let held = |text| Modifiers::parse(text).unwrap();
        let combination = |text, key: &str| Recorded::Combination {
            held: held(text),
            key: key.to_owned(),
        };
        assert_eq!(
            Recorded::of(held("ctrl+alt"), 0x41),
            combination("ctrl+alt", "a")
        );
        assert_eq!(
            Recorded::of(held("shift"), 0x74),
            combination("shift", "f5")
        );
        assert_eq!(
            Recorded::of(Modifiers::default(), 0x1b),
            Recorded::CalledOff
        );
        // A key by itself, one Shift alone makes type, or one a
        // combination has no name for makes none.
        assert_eq!(Recorded::of(Modifiers::default(), 0x41), Recorded::Lone);
        assert_eq!(Recorded::of(held("shift"), 0x41), Recorded::Lone);
        assert_eq!(Recorded::of(held("shift"), 0xbe), Recorded::Lone);
        assert_eq!(Recorded::of(held("ctrl"), 0xba), Recorded::Lone);
    }

    #[test]
    fn ctrl_and_esc_alone_stand_for_the_windows_key() {
        let held = |text| Modifiers::parse(text).unwrap();
        assert!(is_start_combination(0x1b, held("ctrl")));
        assert!(!is_start_combination(0x1b, held("ctrl+shift")));
        assert!(!is_start_combination(0x1b, Modifiers::default()));
        assert!(!is_start_combination(0x0d, held("ctrl")));
    }

    #[test]
    fn alt_and_f4_alone_close_the_desktop() {
        let held = |text| Modifiers::parse(text).unwrap();
        assert!(is_close_combination(0x73, held("alt")));
        assert!(!is_close_combination(0x73, held("ctrl+alt")));
        assert!(!is_close_combination(0x73, Modifiers::default()));
        assert!(!is_close_combination(0x74, held("alt")));
    }

    #[test]
    fn the_key_by_itself_is_a_lone_press() {
        let mut press = LonePress::default();
        assert!(!press.key(true, true, false));
        assert!(!press.key(true, true, false));
        assert!(press.key(true, false, false));
        assert!(!press.key(true, false, false));
    }

    #[test]
    fn another_key_in_between_makes_it_a_combination() {
        let mut press = LonePress::default();
        press.key(true, true, false);
        press.key(false, true, false);
        press.key(false, false, false);
        assert!(!press.key(true, false, false));
        press.key(true, true, false);
        assert!(press.key(true, false, false));
    }

    #[test]
    fn a_key_kept_from_windows_makes_it_a_combination() {
        let mut press = LonePress::default();
        press.key(true, true, false);
        press.joined();
        assert!(!press.key(true, false, false));
    }

    #[test]
    fn a_modifier_held_before_makes_it_a_combination() {
        let mut press = LonePress::default();
        press.key(true, true, true);
        assert!(!press.key(true, false, false));
    }

    #[test]
    fn other_keys_alone_are_nothing() {
        let mut press = LonePress::default();
        assert!(!press.key(false, true, false));
        assert!(!press.key(false, false, false));
        assert!(!press.key(true, false, false));
    }
}
