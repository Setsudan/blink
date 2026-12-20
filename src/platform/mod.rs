//! OS-specific window chrome, monitors, autostart, settings, and session events.
//!
//! Windows implementations live next to this file. Linux lives under `linux/`.
//! Other unix targets (for example macOS) compile against no-op stubs so the
//! crate still builds, with platform extras disabled.

mod events;
mod monitor;

pub use monitor::MonitorBounds;

#[cfg(windows)]
mod autostart;
#[cfg(windows)]
pub mod settings_dialog;
#[cfg(windows)]
mod single_instance;
#[cfg(windows)]
pub mod system_events;
#[cfg(windows)]
mod windows_chrome;

#[cfg(windows)]
pub use autostart::sync as autostart_sync;
#[cfg(windows)]
pub use single_instance::acquire as single_instance_acquire;

#[cfg(windows)]
pub use windows_chrome::{
    PreBreakToast, SecondaryDimOverlays, cursor_monitor_bounds, force_window_bounds,
    force_window_bounds_physical, native_window_id_from_frame, other_fullscreen_window_on_monitor,
    seconds_since_last_input, suppress_window_chrome,
};

/// True when the app can move and resize its own window natively.
#[cfg(windows)]
pub fn native_window_control() -> bool {
    true
}

/// Current local hour (0-23) via GetLocalTime.
#[cfg(windows)]
pub fn local_hour() -> u8 {
    use windows_sys::Win32::System::SystemInformation::{GetLocalTime, SYSTEMTIME};
    unsafe {
        let mut st = std::mem::zeroed::<SYSTEMTIME>();
        GetLocalTime(&mut st);
        st.wHour as u8
    }
}

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::{
    PreBreakToast, SecondaryDimOverlays, autostart_sync, cursor_monitor_bounds,
    force_window_bounds, force_window_bounds_physical, native_window_control,
    native_window_id_from_frame, other_fullscreen_window_on_monitor, seconds_since_last_input,
    single_instance_acquire, suppress_window_chrome,
};
#[cfg(target_os = "linux")]
pub mod settings_dialog {
    pub use super::linux::settings_dialog::*;
}
#[cfg(target_os = "linux")]
pub mod system_events {
    pub use super::linux::system_events::*;
}

/// Current local hour (0-23) via libc localtime_r.
#[cfg(target_os = "linux")]
pub fn local_hour() -> u8 {
    #[repr(C)]
    struct Tm {
        tm_sec: i32,
        tm_min: i32,
        tm_hour: i32,
        tm_mday: i32,
        tm_mon: i32,
        tm_year: i32,
        tm_wday: i32,
        tm_yday: i32,
        tm_isdst: i32,
        tm_gmtoff: i64,
        tm_zone: *const u8,
    }
    unsafe extern "C" {
        fn time(t: *mut i64) -> i64;
        fn localtime_r(timep: *const i64, result: *mut Tm) -> *mut Tm;
    }
    unsafe {
        let mut t: i64 = 0;
        time(&mut t);
        let mut tm = std::mem::zeroed::<Tm>();
        if localtime_r(&t, &mut tm).is_null() {
            // Fallback: UTC hour
            return ((t / 3600) % 24) as u8;
        }
        tm.tm_hour as u8
    }
}

// Fallback stubs for other non-Windows platforms (e.g. macOS): the app builds
// and runs, but platform-specific extras are disabled.
/// No-op on stub platforms.
#[cfg(not(any(windows, target_os = "linux")))]
pub fn autostart_sync(_desired: bool) {}

/// Stub platforms cannot move the native window.
#[cfg(not(any(windows, target_os = "linux")))]
pub fn native_window_control() -> bool {
    false
}

/// Fallback: UTC hour.
#[cfg(not(any(windows, target_os = "linux")))]
pub fn local_hour() -> u8 {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    ((secs / 3600) % 24) as u8
}

#[cfg(not(any(windows, target_os = "linux")))]
pub mod settings_dialog {
    use crate::user_config::UserConfig;

    /// Result of a settings dialog session.
    #[derive(Debug)]
    pub enum SettingsDialogResult {
        /// User saved a new config.
        Save(UserConfig),
        /// User cancelled or the dialog was closed.
        Cancelled,
    }

    /// No-op on stub platforms.
    pub fn open(_config: &UserConfig) {}
    /// No-op on stub platforms.
    pub fn close() {}
    /// Always false on stub platforms.
    pub fn is_open() -> bool {
        false
    }
    /// Always `None` on stub platforms.
    pub fn take_result() -> Option<SettingsDialogResult> {
        None
    }
    /// Stub platforms have no deferred settings viewport.
    pub fn keep_alive() {}
}

/// No-op on stub platforms.
#[cfg(not(any(windows, target_os = "linux")))]
pub fn suppress_window_chrome(_cc: &eframe::CreationContext<'_>) {}

/// No-op on stub platforms.
#[cfg(not(any(windows, target_os = "linux")))]
pub fn force_window_bounds(_frame: &eframe::Frame, _x: f32, _y: f32, _w: f32, _h: f32) {}

/// No-op on stub platforms.
#[cfg(not(any(windows, target_os = "linux")))]
pub fn force_window_bounds_physical(_frame: &eframe::Frame, _x: f32, _y: f32, _w: f32, _h: f32) {}

/// Always `None` on stub platforms.
#[cfg(not(any(windows, target_os = "linux")))]
pub fn cursor_monitor_bounds() -> Option<MonitorBounds> {
    None
}

/// Always empty on stub platforms.
#[cfg(not(any(windows, target_os = "linux")))]
pub fn enumerate_monitors() -> Vec<MonitorBounds> {
    Vec::new()
}

/// Always `None` on stub platforms.
#[cfg(not(any(windows, target_os = "linux")))]
pub fn seconds_since_last_input() -> Option<f64> {
    None
}

/// Always false on stub platforms.
#[cfg(not(any(windows, target_os = "linux")))]
pub fn other_fullscreen_window_on_monitor(
    _monitor: MonitorBounds,
    _self_id: Option<isize>,
) -> bool {
    false
}

/// Native window id of `frame`, used to exclude Blink from fullscreen checks.
#[cfg(not(any(windows, target_os = "linux")))]
pub fn native_window_id_from_frame(_frame: &eframe::Frame) -> Option<isize> {
    None
}

/// No-op dim overlays on stub platforms.
#[cfg(not(any(windows, target_os = "linux")))]
pub struct SecondaryDimOverlays;

#[cfg(not(any(windows, target_os = "linux")))]
impl SecondaryDimOverlays {
    /// Empty stub.
    pub fn new() -> Self {
        Self
    }

    /// Always armed so the app does not retry overlay creation.
    pub fn is_armed(&self) -> bool {
        true
    }

    /// No-op on stub platforms.
    pub fn show(&mut self, _exclude: MonitorBounds, _alpha: f32) {}

    /// No-op on stub platforms.
    pub fn set_alpha(&self, _alpha: f32) {}

    /// No-op on stub platforms.
    pub fn clear(&mut self) {}
}

#[cfg(not(any(windows, target_os = "linux")))]
impl Default for SecondaryDimOverlays {
    fn default() -> Self {
        Self::new()
    }
}

/// Always succeeds on stub platforms.
#[cfg(not(any(windows, target_os = "linux")))]
pub fn single_instance_acquire() -> bool {
    true
}

#[cfg(not(any(windows, target_os = "linux")))]
pub mod system_events {
    pub use super::events::SystemEvent;

    /// No-op on stub platforms.
    pub fn start(_hotkeys_enabled: bool, _wake: Box<dyn Fn() + Send + Sync + 'static>) {}

    /// Always empty on stub platforms.
    pub fn drain() -> Vec<SystemEvent> {
        Vec::new()
    }

    /// No-op on stub platforms.
    pub fn set_hotkeys_enabled(_enabled: bool) {}
}

/// No-op toast on stub platforms.
#[cfg(not(any(windows, target_os = "linux")))]
pub struct PreBreakToast;

#[cfg(not(any(windows, target_os = "linux")))]
impl PreBreakToast {
    /// Empty stub.
    pub fn new() -> Self {
        Self
    }

    /// No-op on stub platforms.
    pub fn show(&mut self, _text: &str) {}

    /// No-op on stub platforms.
    pub fn set_text(&mut self, _text: &str) {}

    /// No-op on stub platforms.
    pub fn hide(&mut self) {}
}

#[cfg(not(any(windows, target_os = "linux")))]
impl Default for PreBreakToast {
    fn default() -> Self {
        Self::new()
    }
}
