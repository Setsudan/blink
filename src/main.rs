//! Blink entry point: single-instance guard, idle viewport, and eframe bootstrap.
//!
//! Between breaks the window is a tiny off-screen transparent rectangle so the
//! timer keeps running without a visible bar.

#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod assets;
mod audio;
mod config;
mod domain;
mod easing;
mod logutil;
mod paths;
mod platform;
mod tray;
mod ui;
mod user_config;
mod viewport;

use eframe::egui;

use crate::app::BlinkApp;
use crate::config::{IDLE_WINDOW_POS, IDLE_WINDOW_SIZE};
use crate::platform::{single_instance_acquire, suppress_window_chrome};

fn main() -> eframe::Result {
    logutil::init();
    if !single_instance_acquire() {
        return Ok(());
    }
    logutil::log("main: starting eframe");

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_decorations(false)
            .with_transparent(true)
            .with_mouse_passthrough(true)
            .with_taskbar(false)
            .with_has_shadow(false)
            .with_inner_size(IDLE_WINDOW_SIZE)
            .with_min_inner_size(IDLE_WINDOW_SIZE)
            .with_max_inner_size(IDLE_WINDOW_SIZE)
            .with_position(IDLE_WINDOW_POS),
        ..Default::default()
    };

    eframe::run_native(
        "Blink",
        options,
        Box::new(|cc| {
            logutil::log("main: creating BlinkApp");
            suppress_window_chrome(cc);
            Ok(Box::new(BlinkApp::new(&cc.egui_ctx)))
        }),
    )
}
