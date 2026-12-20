//! Shared queue for OS session events and global hotkeys.
//!
//! Listener threads push events; the UI thread drains them once per frame.
//! `wake` is invoked after each push so the off-screen idle window can repaint.

use std::sync::Mutex;

/// OS and hotkey events delivered to the app loop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemEvent {
    /// Machine is entering suspend.
    Suspend,
    /// Machine resumed from suspend.
    Resume,
    /// Session was locked.
    SessionLock,
    /// Session was unlocked.
    SessionUnlock,
    /// Global hotkey: start a break now.
    HotkeyBreakNow,
    /// Global hotkey: toggle pause.
    HotkeyTogglePause,
}

static EVENTS: Mutex<Vec<SystemEvent>> = Mutex::new(Vec::new());
static WAKE: Mutex<Option<Box<dyn Fn() + Send + Sync + 'static>>> = Mutex::new(None);

/// Register the callback invoked after each queued event.
pub fn set_wake(wake: Box<dyn Fn() + Send + Sync + 'static>) {
    if let Ok(mut slot) = WAKE.lock() {
        *slot = Some(wake);
    }
}

/// Enqueue `event` and wake the UI thread.
pub fn push(event: SystemEvent) {
    if let Ok(mut events) = EVENTS.lock() {
        events.push(event);
    }
    if let Ok(wake) = WAKE.lock()
        && let Some(wake) = wake.as_ref()
    {
        wake();
    }
}

/// Take all queued events since the last drain.
pub fn drain() -> Vec<SystemEvent> {
    EVENTS
        .lock()
        .map(|mut events| std::mem::take(&mut *events))
        .unwrap_or_default()
}
