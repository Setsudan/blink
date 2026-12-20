//! Compile-time layout, paint, and default timing constants.
//!
//! Persisted user values live in `user_config`; this module holds the defaults
//! and the overlay metrics that are not user-editable.

/// Tiny invisible idle window keeps the eframe loop alive without a visible bar.
/// (Hiding with Visible(false) stalls viewport commands on Windows.)
/// On Linux the width is 2 because winit's Wayland backend clamps the minimum
/// window width to 2 (min > max of 1 would be a protocol error).
#[cfg(windows)]
pub const IDLE_WINDOW_SIZE: [f32; 2] = [1.0, 1.0];
#[cfg(not(windows))]
pub const IDLE_WINDOW_SIZE: [f32; 2] = [2.0, 1.0];
/// Off-screen idle position so the tiny window does not flash on the desktop.
pub const IDLE_WINDOW_POS: [f32; 2] = [-32.0, -32.0];
/// Break overlay eye icon size in logical pixels.
pub const BREAK_ICON_SIZE: f32 = 72.0;
/// Overlay eye raster size in pixels.
pub const OVERLAY_ICON_PX: u32 = 256;
/// Tray icon raster size in pixels.
pub const TRAY_ICON_PX: u32 = 32;

/// Default work interval between breaks.
pub const WORK_SECS: f64 = 20.0 * 60.0;
/// Default snooze delay after dismissing a break early.
pub const SNOOZE_SECS: f64 = 3.0 * 60.0;
/// Default maximum snoozes per work cycle.
pub const MAX_SNOOZES: u32 = 3;
/// Default hold duration of a break.
pub const BREAK_SECS: f64 = 20.0;
/// Transparent fullscreen expand before fade-in, so resize does not flash.
pub const PREPARE_SECS: f64 = 0.15;
/// Default overlay fade-in duration.
pub const FADE_IN_SECS: f64 = 2.8;
/// Default overlay fade-out duration.
pub const FADE_OUT_SECS: f64 = 1.4;

/// Default overlay background.
pub const BREAK_FILL: [u8; 3] = [0xef, 0xef, 0xef];
/// Snooze button fill.
pub const SNOOZE_RED: [u8; 3] = [200, 55, 55];
/// Snooze button fill while hovered.
pub const SNOOZE_RED_HOVER: [u8; 3] = [170, 40, 40];

/// Full blink animation cycle.
pub const BLINK_CYCLE_SECS: f64 = 3.2;
/// Offset within the cycle at which the closed-eye frame is shown.
pub const BLINK_CLOSED_AFTER_SECS: f64 = 3.05;

/// Eye icon vertical offset from the overlay center.
pub const EYE_OFFSET_Y: f32 = 52.0;
/// Snooze button vertical offset from the overlay center.
pub const SNOOZE_BTN_OFFSET_Y: f32 = 8.0;
/// Snooze button size in logical pixels.
pub const SNOOZE_BTN_SIZE: [f32; 2] = [280.0, 40.0];
/// Snooze button corner radius.
pub const SNOOZE_BTN_RADIUS: u8 = 20;
/// Overlay alpha at which the snooze button becomes visible.
pub const SNOOZE_VISIBLE_ALPHA: f32 = 0.55;
/// Break message vertical offset from the overlay center.
pub const LABEL_OFFSET_Y: f32 = 80.0;
/// Snooze button label size.
pub const SNOOZE_FONT_SIZE: f32 = 16.0;
/// Break message size.
pub const LABEL_FONT_SIZE: f32 = 42.0;
/// Default overlay text color.
pub const INK_RGB: [u8; 3] = [70, 70, 70];

/// Hold-phase overlay alpha. Kept slightly under 1 so Windows stays on the layered path.
pub const HOLD_ALPHA: f32 = 0.96;
/// Slack used when deciding the window has returned to idle size.
pub const IDLE_SIZE_SLACK: [f32; 2] = [8.0, 8.0];
/// Consecutive idle-sized frames required before leaving break layout.
pub const RESTORE_OK_FRAMES_NEEDED: u32 = 3;
/// Fraction of fade-out after which the window starts shrinking back to idle.
pub const FADE_OUT_SHRINK_RATIO: f64 = 0.2;
/// Idle-window heartbeat interval. Off-screen windows can miss WaitUntil wakeups.
pub const WAKE_INTERVAL_MS: u64 = 500;
/// Tray "Postpone 5 min" delay.
pub const POSTPONE_SECS: u64 = 300;
/// How long the quiet-mode defer toast stays visible.
pub const DEFER_TOAST_SECS: u64 = 5;
/// Pixel slack when testing whether a window covers a monitor.
pub const FULLSCREEN_COVER_SLACK: i32 = 8;
/// Pre-break toast width in physical pixels.
pub const TOAST_W: i32 = 280;
/// Pre-break toast height in physical pixels.
pub const TOAST_H: i32 = 60;
/// Inset of the toast from the monitor's bottom-right corner.
pub const TOAST_MARGIN: i32 = 24;
/// When another app is fullscreen, defer the next break by this long.
pub const QUIET_DEFER_SECS: f64 = 30.0;
/// Reset the work interval after this much keyboard/mouse idle time.
pub const AFK_RESET_SECS: f64 = 3.0 * 60.0;
/// Show a toast this many seconds before a break fires.
pub const WARN_BEFORE_SECS: f64 = 20.0;

/// Default break overlay message.
pub const BREAK_MESSAGE: &str = "Look at something far away";
/// Do-not-disturb default start hour (22:00), disabled by default.
pub const DND_START_HOUR: u8 = 22;
/// Do-not-disturb default end hour (07:00).
pub const DND_END_HOUR: u8 = 7;
