//! Overlay and tray icon rasterization from the bundled SVG assets.

use eframe::egui;

use crate::config::{BLINK_CLOSED_AFTER_SECS, BLINK_CYCLE_SECS, OVERLAY_ICON_PX};

/// Open and closed eye textures used by the break overlay.
pub struct IconSet {
    /// Eyes-open frame.
    pub open: egui::TextureHandle,
    /// Eyes-closed frame, shown near the end of each blink cycle.
    pub closed: egui::TextureHandle,
}

impl IconSet {
    /// Rasterize the bundled eye SVGs into GPU textures.
    pub fn load(ctx: &egui::Context) -> Self {
        Self {
            open: load_svg_icon(ctx, "eye", include_str!("../assets/eye.svg")),
            closed: load_svg_icon(ctx, "eye-closed", include_str!("../assets/eye-closed.svg")),
        }
    }

    /// Texture for the current blink phase. `time` is seconds since app start.
    pub fn current_eye(&self, time: f64) -> &egui::TextureHandle {
        let blink_cycle = time % BLINK_CYCLE_SECS;
        if blink_cycle > BLINK_CLOSED_AFTER_SECS {
            &self.closed
        } else {
            &self.open
        }
    }
}

/// Rasterize an SVG after substituting `currentColor` with `tint_hex`.
pub(crate) fn rasterize_svg(
    svg: &str,
    tint_hex: &str,
    size: u32,
) -> Result<egui::ColorImage, Box<dyn std::error::Error>> {
    let svg = svg.replace("currentColor", tint_hex);
    let image = egui_extras::image::load_svg_bytes_with_size(
        svg.as_bytes(),
        egui::load::SizeHint::Size {
            width: size,
            height: size,
            maintain_aspect_ratio: true,
        },
        &Default::default(),
    )?;
    Ok(image)
}

fn load_svg_icon(ctx: &egui::Context, name: &str, svg: &str) -> egui::TextureHandle {
    let image = rasterize_svg(svg, "#ffffff", OVERLAY_ICON_PX)
        .unwrap_or_else(|err| panic!("failed to rasterize {name}: {err}"));
    ctx.load_texture(name, image, egui::TextureOptions::LINEAR)
}
